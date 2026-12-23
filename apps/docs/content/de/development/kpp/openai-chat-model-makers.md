---
title: Chat-Completions-Modellhersteller
description: Was die Modellhersteller, die ihre eigenen Modelle über Chat Completions bereitstellen, ergänzen, und wie der Codec ihnen begegnet.
order: 6
nav: Modellhersteller
---

Modellhersteller, die ihre eigenen Modelle bereitstellen, etwa DeepSeek, Moonshot und Cohere, sprechen [OpenAI Chat Completions](openai-chat.md) mit eigenen Unterschieden. Schlagen Sie hier nach, was jeder ergänzt, bevor Sie sein Profil ändern; ihre Profile stehen in der Tabelle der [Anbieterprofile](openai-chat-providers.md#anbieterprofile), und die anderen Anbieter stehen unter [Chat-Completions-Anbieter](openai-chat-providers.md).

Ihre Fixtures liegen in `fixtures/openai_chat/providers/<id>/` ([Fixtures](fixtures.md)).

## DeepSeek

Quellen: die [API-Referenz](https://api-docs.deepseek.com/api/create-chat-completion), der [Leitfaden zum Thinking-Modus](https://api-docs.deepseek.com/guides/thinking_mode/) und die [Fehlercodes](https://api-docs.deepseek.com/quick_start/error_codes) von DeepSeek, gelesen am 2026-10-19, und die Live-Aufzeichnungen in `fixtures/openai_chat/providers/deepseek/`.

| DeepSeek-Feld | KPP | Hinweise |
|---|---|---|
| `thinking` (Anfrage) | Extras | Abgelehnt, wenn die Anfrage an einen anderen Dialekt geht, wie andere Felder, die nur Chat kennt. |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Über `reasoning_fields` des Profils. Chat-Apps erhalten sie unverändert zurück, und ein Assistant-Turn einer Chat-App, der eines trägt, schickt es an DeepSeek zurück. Apps von Anthropic Messages erhalten einen `thinking`-Block und Apps von Responses ein Reasoning-Item; schicken sie es zurück, geht es als `reasoning_content` an DeepSeek zurück ([Reasoning](reasoning.md)), wie es sein Thinking-Modus in Runden mit Tool-Aufrufen erwartet. |
| `usage.prompt_cache_hit_tokens`, `prompt_cache_miss_tokens` | `raw` der Nutzung | Die Treffer entsprechen `prompt_tokens_details.cached_tokens`, das als Cache-Lesezugriff typisiert ist. |

DeepSeek kompiliert jedes `pattern` im Parameter-Schema eines Tools, wenn das Modell Tools aufrufen darf, und lehnt die Anfrage mit 400 `Invalid schema for function '<name>': "<pattern>" is not a "regex"` ab, wenn seine Engine eines nicht lesen kann; mit `tool_choice: "none"` sieht es sie nicht an. Live über ein Kaeso-Gateway am 2026-11-07 geprüft, ein Pattern pro Anfrage: Es nimmt `\x00`, `\u0000`, `\u{41}`, `\cA`, `\p{L}`, `\p{Letter}`, Lookahead und Lookbehind, eine nummerierte Rückreferenz auf eine vorhandene Gruppe, possessives `a++` und verschachtelte Quantoren an; es lehnt `\0` ab (Claude Codes Artifact-Tool sendet `^[^\0]*$`), oktales `\07`, `\1` ohne Gruppe, `\Z`, `\x0`, eine atomare Gruppe `(?>a)`, `[\b]`, `[]`, ein nacktes `a{`, eine ungeschlossene Gruppe und `(?<x>a)\k<x>`. `tool_patterns(ToolPatterns::Compiled)` im Profil schreibt die ECMAScript-Escapes darunter um, die ihre Bedeutung behalten (`\0` → `\x00`, `[\b]` → `[\x08]`), und lässt ein Pattern mit benannter Rückreferenz oder leerer Klasse weg; der Rest ist auch kein gültiges ECMAScript und erreicht DeepSeek wie gesendet ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)).
| `: keep-alive`-Zeilen und leere Zeilen, solange der Server ausgelastet ist | `Extra` | Nur im selben Dialekt, wie andere SSE-Kommentare. |
| HTTP 402 | `Billing` | Ein aufgebrauchtes Guthaben, was auch immer `code` sagt. |
| HTTP 422 für eine `developer`-Nachricht | `InvalidRequest` | DeepSeek kennt die Rolle nicht; die App erhält den Fehler von DeepSeek. |
| zusätzliche Modellfelder (`name`, `context_window`, `max_output_tokens`, `input_modalities`, `output_modalities`, `effort`, `api_capabilities`) | Modell-Extras | Die Modellliste von DeepSeek hat kein `created`. |

## SpaceX

Quellen: die [Chat-Completions-Referenz](https://docs.x.ai/developers/rest-api-reference/inference/chat-completions) und die [Modellreferenz](https://docs.x.ai/developers/rest-api-reference/inference/models) von xAI, gelesen am 2026-10-19, und die Live-Aufzeichnungen in `fixtures/openai_chat/providers/xai/`. Das eigene Format von SpaceX ist [OpenAI Responses](openai-responses.md#anbieter-mit-diesem-format); ein Modell erreicht Chat Completions über sein `egress_dialect`.

| SpaceX-Feld | KPP | Hinweise |
|---|---|---|
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Über `reasoning_fields` des Profils. Chat-Apps erhalten sie unverändert zurück; Apps von Anthropic Messages erhalten einen `thinking`-Block und Apps von Responses ein Reasoning-Item ([Reasoning](reasoning.md)). |
| `citations`, `system_fingerprint`, `service_tier` | Extras | Gegenüber anderen Dialekten weggelassen. |
| `max_completion_tokens` (Anfrage) | `sampling.max_output_tokens` | SpaceX wendet es nur auf die sichtbare Ausgabe an, nicht auf Reasoning-Token (Chat-Completions-Referenz; `responses/recorded-max-completion-tokens-reasoning`: 20 verlangt, 18 sichtbare und 271 Reasoning-Token). Die Nutzung zählt beides, daher kann die Ausgabe das Limit übersteigen; das Gateway reserviert für ein Reasoning-Modell von SpaceX (`reasoning_beyond_output_limit` in `PROVIDERS`) unter harten Budgets und Token-Raten das Ausgabelimit des Modells ([Limits und Budgets](../../console/limits-and-budgets.md)). |
| `usage.num_sources_used`, `cost_in_usd_ticks`, `prompt_tokens_details.text_tokens` und `image_tokens` | `raw` der Nutzung | Die Token-Zahlen sind wie oben typisiert. SpaceX lässt das Reasoning aus `completion_tokens` heraus und zählt es in `total_tokens`, daher ist die Ausgabe `completion_tokens` plus `reasoning_tokens`. |
| `{"error": "<message>"}`, bei einem 400 mit `"code": "invalid-argument"` | `KppError` | Der String ist die Meldung, und Apps erhalten sie in der OpenAI-Fehlerform mit dem Status von SpaceX. Ein falscher Schlüssel ist ein 400, dessen Meldung mit `Incorrect API key provided` beginnt; die `refused_key_messages` von SpaceX nennen sie, daher meldet das Gateway einen abgelehnten Schlüssel. |
| `presence_penalty` für ein Reasoning-Modell, `reasoning_effort` für ein Modell ohne Reasoning | | SpaceX antwortet mit 400, und dieser Fehler erreicht die App. Eine Aufwandsstufe für ein Modell, das der Katalog ohne Reasoning führt, lässt das Gateway weg ([Modelle ohne Aufwandsstufen](reasoning.md#modelle-ohne-aufwandsstufen)). |
| `search_parameters` (Anfrage) | Extras | SpaceX antwortet mit 410, weil die Live-Suche abgekündigt ist; die App erhält den 410. |
| zusätzliche Modellfelder (`aliases`, Preise in US-Cent pro 100 Millionen Token, `capabilities.reasoning_effort`, `pricing` für Bilder) | Modell-Extras | |

## Moonshot

Quellen: Moonshots Seiten zu [Chat Completions](https://platform.kimi.ai/docs/api/chat), [Modellparametern](https://platform.kimi.ai/docs/api/models-overview), [Thinking](https://platform.kimi.ai/docs/guide/use-thinking-models), [Partial Mode](https://platform.kimi.ai/docs/guide/use-partial-mode-feature-of-kimi-api) und [Fehlern](https://platform.kimi.ai/docs/api/errors), gelesen am 2026-10-30, und die Live-Aufnahmen in `fixtures/openai_chat/providers/moonshotai/`, aufgenommen mit `kimi-k2.6` und `kimi-k3`.

| Moonshot-AI-Feld | KPP | Hinweise |
|---|---|---|
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Über `reasoning_fields` im Profil, wie bei DeepSeek. Mit ausgeschaltetem Thinking sendet Moonshot `reasoning_content: ""`, das ein Extra bleibt. Reasoning, das eine App in einem anderen Format zurückschickt, erreicht Moonshot als `reasoning_content` im Assistenten-Zug, wie Moonshot es für seine Thinking-Modelle verlangt. |
| `thinking: {type}` (Anfrage) | Extras | Der Schalter von `kimi-k2.6`; `kimi-k2.7-code` nimmt nur `enabled` an (sonst 400). Von Chat-Apps gesendet, wie geschrieben; abgelehnt, wenn die Anfrage an einen anderen Dialekt geht, wie andere reine Chat-Felder. |
| `reasoning_effort` | `reasoning.effort` | Die K3-Modelle dokumentieren `low`, `high` und `max`, ebenso KPMR, daher lehnt Kaeso andere Stufen vor dem Senden ab. Moonshot selbst beantwortet auch `none` und schaltet ihr Thinking dann aus (`responses/recorded-reasoning-effort-none`). `kimi-k2.6` schaltet das Thinking bei `none` aus; `kimi-k2.7-code` denkt immer und beantwortet `none` mit 400. |
| `temperature`, `top_p`, `n`, `frequency_penalty`, `presence_penalty` | `sampling` | Jedes Modell nimmt nur einen Wert an: `temperature` 1 (0,6 für `kimi-k2.6` mit ausgeschaltetem Thinking), `top_p` 0,95, `n` 1, Penalties 0. Andere Werte erhalten 400 `invalid temperature: only 1 is allowed for this model` (`errors/recorded-temperature`, `errors/recorded-top-p`). Der Katalog verzeichnet, dass die Modelle keine `temperature` annehmen, daher lässt Kaeso eine außer 1 weg und nennt sie in `kaeso-left-out`; andere Werte erreichen Moonshot so, wie sie gesendet wurden. |
| `max_tokens`, `max_completion_tokens` | `max_output_tokens` | Beide werden beachtet (`responses/recorded-max-tokens-honoured`, `responses/recorded-max-completion-tokens-honoured`); Thinking zählt zum Limit. |
| `partial: true` in der letzten Assistentennachricht | Nachrichten-Extras | Partial Mode: Die Antwort setzt die Nachricht fort und lässt das Vorausgefüllte weg. `partial_prefill()` fügt es für Apps in anderen Formaten hinzu; ohne es antwortet Moonshot neu und wiederholt das Vorausgefüllte (`responses/recorded-prefill-without-partial`). |
| die Rolle `developer` | `Role::System` | Mit 400 abgelehnt; `system_role()` sendet `system`. |
| `usage.cached_tokens` neben `usage.prompt_tokens_details.cached_tokens` und `prompt_tokens_details.cache_write_tokens` | `Usage` | Die Cache-Zahl wird aus `prompt_tokens_details` gelesen; die Kopie auf oberster Ebene bleibt in der Rohnutzung. |
| `logprobs`, `top_logprobs`, `stop`, `seed`, `response_format`, `tool_choice`, `prediction`, `user`, `safety_identifier`, `prompt_cache_key`, `name` in Nachrichten | gesendet | Moonshot nimmt sie an. Auf `tool_choice: "required"` antwortet es mit 400, solange ein Modell denkt (`errors/recorded-tool-choice-required-thinking`). |
| `logit_bias`, `functions`, ein `refusal`-Teil in einer Assistentennachricht | gesendet | Moonshot antwortet mit 400, das die App in ihrem eigenen Format erhält (`errors/recorded-logit-bias-refused`). |
| `audio`, `metadata`, `modalities`, `parallel_tool_calls`, `service_tier`, `store`, `verbosity`, `web_search_options` | abgelehnt | Moonshot antwortet mit 200 und ignoriert sie; das Profil lehnt sie vor dem Senden ab. `parallel_tool_calls: true` wird stattdessen weggelassen ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)). |
| Fehler in OpenAIs Hülle mit Moonshots `type`, etwa `invalid_authentication_error`, `resource_not_found_error` oder `rate_limit_reached_error` | `KppError` | Die Art folgt dem Status; `exceeded_current_quota_error` (429 bei leerem Guthaben) ist eine Ablehnung aus Abrechnungsgründen und `engine_overloaded_error` (429) eine Überlastung, laut Moonshots Fehlerseite (`errors/exceeded-current-quota`, `errors/engine-overloaded`). Die Meldung zum Ratenlimit nennt die Organisation und die Schlüssel-ID des Kontos (`ak-…`); das Gateway entfernt beide aus jeder Fehlermeldung eines Anbieters. |
| `GET /v1/models`: OpenAIs Liste mit `owned_by: "moonshot"` und `context_length`, `supports_reasoning`, `reasoning`, `modalities` und weiteren Feldern je Modell | `ModelList`, Extras | Ein falscher Schlüssel erhält 401, daher erkennt eine Modellprüfung ihn. |

## Perplexity

Quellen: das [OpenAPI-Dokument](https://docs.perplexity.ai/openapi.json) von Perplexity (`POST /v1/sonar`), seine Seiten zur [Migration](https://docs.perplexity.ai/docs/agent-api/migrate-from-sonar/how-to.md) und zu [Ratenlimits](https://docs.perplexity.ai/docs/admin/rate-limits-usage-tiers.md) und die Typen seines [Python-SDK](https://github.com/perplexityai/perplexity-py) im Commit `1a79c5d`, gelesen am 2026-11-12. Es gab keinen Schlüssel, daher sind die Fixtures in `fixtures/openai_chat/providers/perplexity/` aus diesen Quellen gebaut, nicht aufgezeichnet. Perplexity hat den Support für Sonar Chat Completions am 2026-09-27 beendet; es beantwortet sie weiter, über seine Agent API.

| Perplexity-Feld | KPP | Hinweise |
|---|---|---|
| `POST /v1/sonar` | `ChatProfile::at_path` | Perplexity hat kein `/v1/chat/completions`. |
| `search_mode`, `search_domain_filter`, `search_language_filter`, `search_recency_filter`, die Datumsfilter, `return_images`, `return_related_questions`, `enable_search_classifier`, `disable_search`, `language_preference`, `web_search_options` | Extras | Für Chat-Apps wie geschrieben gesendet; aus anderen Formaten, die keine solchen Felder haben, `Unsupported`. |
| `citations`, `search_results`, `images`, `related_questions` | Extras | Gehen an Chat-Apps wie gesendet zurück; gegenüber anderen Dialekten weggelassen, deren Apps den Text mit seinen `[1]`-Markierungen bekommen. |
| `usage.cost`, `citation_tokens`, `num_search_queries`, `search_context_size` | `raw`-Nutzung | Kaeso erfasst Kosten zu den Token-Preisen des Katalogs; `cost.request_cost`, die Gebühr für die Suchen, ist nicht darin. |
| `delta` neben `message` in der Auswahl einer Antwort | Extras | Round-Trip für Chat-Apps. |
| Stream-Chunks mit dem `delta`, der bisherigen Nachricht, den Quellen, einer laufenden `usage`, `status` und `type`, ohne `[DONE]` | Ereignisse, `Usage` | Der Text kommt aus `delta`; die letzte Nutzung zählt. `stream_mode: "concise"` wird abgelehnt. |
| 429 `{"error": {"type": "request_rate_limit_exceeded", "code": 429}}` mit `Retry-After` | `KppError` der Art `RateLimited` | `token_rate_limit_exceeded` nennt das Fenster, `TPM` oder `TPH`. |
| 422 `{"detail": [{"loc", "msg", "type"}]}` | `KppError` der Art `InvalidRequest` | Der erste Eintrag liefert die Meldung und das Feld. |
| `GET /v1/models` | `ModelList` | Nennt die Modelle der Agent API, etwa `perplexity/sonar` und `anthropic/claude-opus-5`, nicht die IDs, die `/v1/sonar` annimmt, daher ist die Modellliste des Anbieters unvollständig. |

## Cohere

Quellen: Coheres Seite [Compatibility API](https://docs.cohere.com/docs/compatibility-api), gelesen am 2026-10-30, und die Live-Aufnahmen in `fixtures/openai_chat/providers/cohere/` mit `command-a-03-2025`, `command-a-reasoning-08-2025` und `command-a-vision-07-2025`. Kaesos Basis-URL ist `https://api.cohere.ai/compatibility`, die `Authorization: Bearer` annimmt.

| Cohere-Feld | KPP | Hinweise |
|---|---|---|
| `developer`-Nachrichten, `max_completion_tokens`, `seed`, `tool_choice` (`auto`, `none`, `required`, eine benannte Funktion), strikte Tools, `response_format` mit JSON-Schema, `image_url`-Teile bei Vision-Modellen | wie bei OpenAI | Aufgenommen in `responses/`. Eine `developer`-Nachricht wirkt wie eine `system`-Nachricht. |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Über `reasoning_fields` des Profils; `completion_tokens_details.reasoning_tokens` zählt es. |
| `reasoning_effort` | `reasoning.effort` | Nur `none` und `high`; der Katalog gibt Coheres Reasoning-Modellen diese beiden Stufen, daher lehnt Kaeso die anderen vor dem Senden ab oder bildet sie ab. Cohere beantwortet `medium` und `low` mit 422 (`errors/recorded-reasoning-effort-medium`). |
| Felder, die Cohere nicht deklariert | — | Cohere antwortet mit 200 und ignoriert sie, daher lehnt das Profil die ab, auf die sich eine App verlässt, etwa `functions` und `web_search_options`. |
| `usage`, mit den leeren `audio_tokens` und Prediction-Token-Angaben | `Usage`, `raw`-Usage | Ein Stream sendet Usage nur mit `stream_options.include_usage`, das das Gateway setzt, in einem letzten Chunk mit `choices: []` (`streams/recorded-stream`; `streams/recorded-stream-no-options` hat keine). |
| Fehler: `{"id", "message"}`, manchmal mit `error_type` | `KppError` | Kein OpenAI-`error`-Objekt. Die Art folgt dem Status: 401 für einen falschen Schlüssel, 404 für ein unbekanntes Modell, 400 und 422 für eine Anfrage, die Cohere ablehnt. Apps erhalten einen OpenAI-Fehler mit Coheres Meldung, ``The provider returned an error (HTTP 404): model '…' not found, …``; `openai_chat::tests::cohere_error_bodies_reach_apps_with_cohere_message_and_status` prüft jeden aufgenommenen Body statt des Round-Trips. Manche Werte lehnt erst Cohere nach dem Senden ab: `frequency_penalty` zusammen mit `presence_penalty`, `logprobs` bei den meisten Modellen, `max_tokens` über dem Ausgabelimit des Modells, Bilder an ein Modell ohne Vision sowie `file`- und `input_audio`-Teile. |
| `GET /v1/models`, `GET /v1/models/{model}` | `ModelList`, `ModelInfo` | OpenAIs Form mit `owned_by: "cohere"`; beide lehnen einen falschen Schlüssel mit 401 ab (`errors/list-invalid-api-key`). |

Coheres eigene Chat-API-Felder (`documents`, `citation_options`, `connectors`) und Rerank sind über die Compatibility API nicht erreichbar. Beim Aufnehmen streamte Cohere manchmal Tokens, die die Frage nicht beantworteten, und antwortete einmal mit 422 `NO_VALID_RESPONSE_GENERATED` (`errors/recorded-no-valid-response`); beide Male klappte es beim nächsten Versuch.

## QwenCloud

Quellen: die Seiten [OpenAI-Kompatibilität](https://www.alibabacloud.com/help/en/model-studio/compatibility-of-openai-with-dashscope), [Deep Thinking](https://www.alibabacloud.com/help/en/model-studio/deep-thinking) und [API-Schlüssel](https://www.alibabacloud.com/help/en/model-studio/get-api-key) von Alibaba Cloud Model Studio, heute QwenCloud, gelesen am 2026-10-30, und die Live-Aufnahmen in `fixtures/openai_chat/providers/alibaba/`, aufgenommen in der internationalen Region (Singapur) mit `qwen3.7-flash`, `qwen3.8-flash`, `qwen-flash` und `qwen3-vl-plus`. Kaesos Basis-URL ist die von QwenCloud, `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode`, die `Authorization: Bearer` annimmt. Aufgenommen wurde unter `https://dashscope-intl.aliyuncs.com/compatible-mode` von Model Studio, das dieselbe API mit denselben Schlüsseln bedient.

| Model-Studio-Feld | KPP | Hinweise |
|---|---|---|
| `max_completion_tokens`, `seed`, `stop`, beide Penalties, `logprobs`, `tool_choice` (`auto`, `none`, `required`, eine benannte Funktion), `parallel_tool_calls`, `response_format` mit JSON-Schema, die alten `functions`, eine vorausgefüllte Assistentennachricht, `image_url`-Teile bei Vision-Modellen | wie bei OpenAI | Aufgenommen in `responses/`. Ein benanntes `tool_choice` beantwortet QwenCloud mit `finish_reason: "tool_calls"`; `tool_choice` `allowed_tools` erhält 400 (`errors/recorded-allowed-tools`). |
| `enable_thinking`, `thinking_budget` (Anfrage) | `reasoning.mode`, `reasoning.budget_tokens` | Über `thinking_switch` im Profil. QwenCloud lehnt mit 400 ein Budget von 0 oder über 131072 ab, ein Budget, das nicht unter `max_completion_tokens` liegt, und `thinking_budget` bei `kimi-k3` (`errors/recorded-thinking-budget-*`), dazu `enable_thinking: false` bei Modellen, die immer denken (`errors/recorded-thinking-only-model-off`). |
| `reasoning_effort` | `reasoning.effort` | Mit `enable_thinking: true` an Modelle gesendet, deren Katalogeintrag Stufen nennt, etwa `qwen3.8-max` und `kimi-k3`; für die übrigen lässt das Gateway die Stufe weg ([Modelle ohne Aufwandsstufen](reasoning.md#modelle-ohne-aufwandsstufen)). QwenCloud prüft den Wert selbst (`errors/recorded-reasoning-effort-max`). |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Über `reasoning_fields` im Profil. Thinking-Chunks tragen daneben `content: ""`, das keinen Textblock öffnet. Thinking, das eine App zurückschickt, erreicht QwenCloud als `reasoning_content` im Assistenten-Zug, das es annimmt (`responses/recorded-reasoning-sent-back`). |
| `max_tokens` | `max_output_tokens` | Begrenzt nur die Antwort: `max_tokens: 50` mit Thinking ergab 453 Completion-Token (`responses/recorded-max-tokens-beyond-reasoning`), während `max_completion_tokens` beides begrenzt (`responses/recorded-max-completion-tokens-thinking`). Kaeso sendet `max_completion_tokens`, außer eine Chat-App hat `max_tokens` geschrieben, und rechnet bei denkenden Modellen mit dem Ausgabelimit des Modells, wenn es Ausgaben reserviert. |
| `usage.prompt_tokens_details.text_tokens`, `image_tokens`, `completion_tokens_details.text_tokens` | `raw`-Usage | Die eigenen Token-Angaben von QwenCloud. |
| `system_fingerprint`, `request_id` auf oberster Ebene von Fehlern | Extras | Gegenüber anderen Dialekten weggelassen. |
| Argument-Chunks eines Streams mit `id: ""`, dann `id: null` | `Delta::ToolCall` | Sie setzen den Aufruf fort, den der erste Chunk geöffnet hat (`streams/recorded-tools-stream`). |
| Felder, die QwenCloud nicht deklariert | — | QwenCloud antwortet mit 200 und ignoriert sie, daher lehnt das Profil die ab, auf die sich eine App verlässt, etwa `logit_bias`, `store` und `web_search_options`. |
| Fehler in OpenAIs Hülle mit einem `code` wie `invalid_api_key`, `model_not_found` oder `invalid_parameter_error` | `KppError` | Die Art folgt dem Status: 401 für einen falschen Schlüssel, 403, wenn ein Konto im kostenlosen Tarif das Freikontingent eines Modells aufgebraucht hat (`errors/recorded-free-tier-exhausted`), 404 für ein unbekanntes Modell, 400 für den Rest, darunter ein Modell, das nur gestreamte Anfragen beantwortet (`errors/recorded-stream-only-model`). |
| `GET /v1/models`, `GET /v1/models/{model}` | `ModelList`, `ModelInfo` | OpenAIs Form mit `owned_by: "system"`, alle Modelle auf einer Seite mit `first_id` `model-id-0`; beide lehnen einen falschen Schlüssel mit 401 ab (`errors/list-invalid-api-key`). |

QwenCloud beantwortet in dieser Region auch OpenAI Responses unter `/compatible-mode/v1/responses` und Anthropic Messages unter `/apps/anthropic/v1/messages`; aufgenommen und gelistet sind nur Chat Completions und Embeddings. Ein Schlüssel gilt nur in seiner eigenen Region: Die Region China (Peking) ist `https://dashscope.aliyuncs.com/compatible-mode`, mit eigenen Schlüsseln.

## Upstage

Quellen: die [API reference](https://console.upstage.ai/api/chat) von Upstage und seine Seiten [reasoning](https://console.upstage.ai/docs/capabilities/generate/reasoning), [structured outputs](https://console.upstage.ai/docs/capabilities/generate/structured-outputs), [tool calling](https://console.upstage.ai/docs/capabilities/generate/tool-calling) und [error codes](https://console.upstage.ai/docs/resources/error-codes), gelesen am 2026-11-14. Nicht mit einem erfolgreichen Aufruf getestet: Die Antworten und der Stream in `fixtures/openai_chat/providers/upstage/` sind die Beispiele der Referenz und der Leitfäden, der Fehler kam live, ohne gültigen Schlüssel. Die Leitfäden von Upstage schreiben die Basis-URL als `https://api.upstage.ai/v1`, daher ist Kaesos Basis-URL `https://api.upstage.ai`, die `Authorization: Bearer` annimmt; die älteren Pfade `/v1/solar/…` antworten weiterhin. Die Region Korea ist der Host `kr.api.upstage.ai` mit denselben Pfaden.

| Upstage-Feld | KPP | Hinweise |
|---|---|---|
| `message.reasoning`, `delta.reasoning` | `Block::Reasoning` | Über `reasoning_fields` des Profils. Das Thinking ist aus, solange `reasoning_effort` nicht `low` bis `max` ist; `none` und `minimal` schalten es aus. |
| `max_completion_tokens` | `max_tokens` | Die Referenz hat nur `max_tokens` (`max_tokens()`). |
| die Rolle `developer` | `Role::System` | Die Referenz führt `system`, `user`, `assistant` und `tool`, daher sendet `system_role()` `system`. |
| die ID eines Endnutzers | weggelassen | Die Referenz hat kein `user` oder `safety_identifier` (`without_end_user()`). |
| `stop`, `seed`, `logprobs`, `logit_bias`, `metadata`, `store` und die anderen Felder, die die Referenz auslässt | abgelehnt | Die Dokumentation sagt nicht, ob Upstage ein nicht deklariertes Feld ablehnt oder verwirft, daher lehnt das Profil sie ab. |
| `id` als bloße UUID, `system_fingerprint: null`, `logprobs: null`, das `model` eines datierten Stands | Round-Trip | `responses/greeting-doc`. |
| 401 `invalid_api_key` mit `param: ""` | `KppError` | Ein abgelehnter Schlüssel; ein fehlender Schlüssel erhält denselben Body (`errors/recorded-invalid-api-key`). |
| `GET /v1/models` | `ModelList` | Braucht einen Schlüssel und steht nicht in der Referenz, daher ist die Liste unvollständig; ein `GET /v1/models/{model}` gibt es nicht (404 `text/plain`). |

Upstage bietet außerdem eine zustandslose Responses-API und einen Anthropic-Messages-Endpunkt an, die Kaeso nicht nutzt: Responses- und Anthropic-Apps erreichen Upstage über Chat Completions. Eine Token-Zählung gibt es nicht, daher schätzt Kaeso Token-Zählungen selbst. Seine Embeddings nutzen die Form von OpenAI ([OpenAI Embeddings](openai-embeddings.md#upstage)); seine APIs für Dokument-Parsing und OCR sind keine OpenAI-Formate.

## StepFun

Quellen: die [Chat-Completions-Referenz](https://platform.stepfun.ai/docs/en/api-reference/chat/chat-completion-create) von StepFun, seine Anleitungen zu [Reasoning](https://platform.stepfun.ai/docs/en/guides/developer/reasoning), [Prompt-Cache](https://platform.stepfun.ai/docs/en/guides/developer/prompt-cache), [Tool-Aufrufen](https://platform.stepfun.ai/docs/en/guides/developer/tool-call) und [Videos](https://platform.stepfun.ai/docs/en/guides/developer/video-chat) und seine [Fehlercodes](https://platform.stepfun.ai/docs/en/api-reference/error-codes), dazu die [Referenz](https://platform.stepfun.com/docs/zh/api-reference/chat/chat-completion-create) und die [Fehlercodes](https://platform.stepfun.com/docs/zh/api-reference/error-codes) seines Dienstes in China, gelesen am 2026-11-14. Es gab keinen Schlüssel: Die Antworten und der Text-Stream in `fixtures/openai_chat/providers/stepfun-ai/` sind die Beispiele der Referenz und der Anleitungen, die Antworten und der Stream mit Reasoning sind aus der Referenz gebaut, und die Schlüsselfehler kamen live, ohne gültigen Schlüssel. Kaesos Basis-URL ist `https://api.stepfun.ai` (`https://api.stepfun.com` für den Dienst in China), die `Authorization: Bearer` annimmt.

| StepFun-Feld | KPP | Hinweise |
|---|---|---|
| `message.reasoning`, `delta.reasoning` und `reasoning_content` mit `reasoning_format: "deepseek-style"` | `Block::Reasoning` | Über `reasoning_fields` des Profils. Die Referenz des Dienstes in China sendet beide Felder mit demselben Text: Das erste wird gelesen, das andere bleibt ein Extra (`responses/both-reasoning-fields-schema`). |
| `reasoning_format` (Anfrage) | Extras | Abgelehnt, wenn die Anfrage an einen anderen Dialekt geht, wie andere reine Chat-Felder. |
| `usage.cached_tokens` neben den Zählungen | `cache_read_tokens` | Gelesen, wenn `prompt_tokens_details.cached_tokens`, das die Referenz des Dienstes in China nennt, fehlt (`responses/cached-doc`); `prompt_tokens` enthält die Token aus dem Cache. |
| `max_completion_tokens`, die Rolle `developer` | `max_tokens`, `Role::System` | Die Referenz hat nur `max_tokens` und die Rollen `system`, `user`, `assistant` und `tool` (`max_tokens()`, `system_role()`). |
| `video_url`-Teile | `Block::Video` | `with_video_url()`. |
| `user`, `safety_identifier`, das `prompt_cache_key` einer Responses-App | weggelassen | Die Referenz hat kein Feld für den Endnutzer oder einen Cache-Schlüssel, und StepFun speichert Prompts selbst im Cache (`without_end_user()`, `without_cache_key()`). |
| `stream_options` | weggelassen | Jeder Chunk trägt die laufende Nutzung, ohne dass danach gefragt wird (`without_stream_options()`, `streams/text-doc`). |
| `presence_penalty`, `seed`, `logprobs`, `logit_bias`, `parallel_tool_calls`, `prompt_cache_key`, `store` und die anderen Felder, die die Referenz nicht nennt | abgelehnt | Ob StepFun nicht deklarierte Felder ablehnt oder verwirft, ist nicht dokumentiert, daher lehnt das Profil sie vor dem Senden ab; `parallel_tool_calls: true` erlaubt nur parallele Aufrufe und wird weggelassen, ebenso ein [neutraler Wert](sampling.md#neutrale-werte) wie `store: false` und `name` in Nachrichten ([Namen von Teilnehmern](openai-chat.md#namen-von-teilnehmern)). `tool_choice`, das die Anleitungen von StepFun senden, wird gesendet. |
| `finish_reason: ""` und `role: ""` vor dem letzten Chunk | keiner | Als kein Wert gelesen, wie bei anderen Anbietern. |
| ein Tool-Aufruf mit `finish_reason: "stop"` | `StopReason::EndTurn` | Beide dokumentierten Antworten mit Tool-Aufruf enden so (`responses/tools-doc`). Die Chat-Zuordnung liest `stop` als Ende einer Runde, daher erhält eine Anthropic-App den `tool_use`-Block mit `stop_reason: "end_turn"`. |
| Fehler als `{"error": {"message", "type"}}` ohne `code` | `KppError` | Die Art folgt dem Status, und die Kennung von StepFun steht in `type`. Die 429 `project_credit_limit_exceeded` und `member_project_credit_limit_exceeded` des Dienstes in China sind Abrechnungsfehler, keine Ratenlimits. |
| `GET /v1/models` | `ModelList` | Braucht einen Schlüssel und listet Chat- und Sprachmodelle gemeinsam (`models/list-doc`), daher erkennt eine Modellprüfung einen falschen Schlüssel. |

Der Anthropic-Messages-Endpunkt von StepFun, seine Responses API und seine Token-Zählung (`/v1/token/count`) werden nicht genutzt: Jede App erreicht StepFun über Chat Completions, und Kaeso schätzt Token-Zählungen selbst. `input_audio` nimmt eine Data-URL ohne `format` an, für die Audio-Chat-Modelle von StepFun, die KPMR nicht listet; seine APIs für Sprache, Transkription und Echtzeit werden ebenfalls nicht genutzt.

## Volcengine Ark

Quellen: die Seite [base URL and authentication](https://docs.volcengine.com/docs/zh/ark/base-url-and-authentication.md) von Ark, seine Referenz [Chat API](https://docs.volcengine.com/docs/zh/ark/chat-api.md) (aktualisiert am 2026-11-12), sein Leitfaden [deep thinking](https://docs.volcengine.com/docs/zh/ark/deep-thinking.md), seine Seiten zur [Modellliste](https://docs.volcengine.com/docs/zh/ark/models-api.md) und zu den [Fehlercodes](https://docs.volcengine.com/docs/zh/ark/error-codes.md), gelesen am 2026-11-14. Nicht mit einem erfolgreichen Aufruf getestet: Die Antworten, der Stream und die Liste in `fixtures/openai_chat/providers/volcengine/` sind Beispiele der Referenz und des Leitfadens, ein Stream wurde im Issue eines anderen Projekts veröffentlicht, und die Schlüsselfehler kamen live, ohne gültigen Schlüssel. Kaesos Basis-URL ist `https://ark.cn-beijing.volces.com/api/v3`, mit `Authorization: Bearer`.

| Volcengine-Ark-Feld | KPP | Hinweise |
|---|---|---|
| `<base>/chat/completions`, `<base>/models` | die API-Wurzel des Anbieters | Die API von Ark liegt unter `/api/v3`, nicht `/v1`; die Basis-URL endet dort und die Wurzel ist leer ([API-Wurzeln](openai-chat-inference-clouds.md#api-wurzeln)). |
| `thinking: {"type": "enabled" \| "disabled"}` | `reasoning` | `thinking_type()`: Die Modelle denken von sich aus, und `minimal` schaltet das Thinking von Seed aus, ist bei DeepSeek V4.1 Flash aber `low`, daher geht ausgeschaltetes Thinking nur als Schalter. |
| `reasoning_effort` (`none` bis `max`) | `reasoning.effort` | Jedes Modell mit Thinking-Stufen nimmt alle sieben Werte an und bildet sie auf seine eigenen Stufen ab. |
| `message.reasoning_content`, `delta.reasoning_content` | `Block::Reasoning` | Über `reasoning_fields` des Profils; Assistant-Nachrichten nehmen es zurück. |
| `message.encrypted_content`, `delta.encrypted_content` | Extras und ein Opaque des Reasoning-Blocks | `encrypted_reasoning_field`: Eine Chat-App erhält und sendet es unverändert; andere Apps tragen es in ihrem Reasoning-Träger, und Kaeso schreibt es wieder an die Assistant-Nachricht, wie Ark es bei Tool-Aufrufen über mehrere Züge verlangt (`responses/tools-encrypted-content-doc`, `requests/tools-encrypted-content-replay-doc`). |
| `max_completion_tokens`, `max_tokens` | `max_output_tokens` | `max_completion_tokens` zählt Thinking und Antwort, bis 65536; `max_tokens` bei den meisten Modellen nur die Antwort. Wie von der App geschrieben gesendet, Kaesos eigene Grenze als `max_completion_tokens`; der Anbieter hat `reasoning_beyond_output_limit`. |
| die ID eines Endnutzers | weggelassen | Kein `user` oder `safety_identifier` (`without_end_user()`). |
| `service_tier` (`auto`, `default`, `fast`, `flex`) | Extras | Unverändert gesendet; OpenAIs `priority` und `scale` werden abgelehnt (`refusing_values`). |
| `web_search_options` | Extras | Nur Doubao Search; `{}` schaltet es ein. `search_context_size` und `user_location` bewirken nichts und werden abgelehnt. Antworten tragen `url_citation`-Annotationen ohne Offsets und `usage.tool_usage.web_search` (`responses/web-search-doc`). |
| `seed`, `n`, `metadata`, `store`, `modalities`, `audio`, `prediction`, `prompt_cache_retention`, `functions`, `function_call` | abgelehnt | Nicht im Schema, und Ark dokumentiert nicht, ob es nicht deklarierte Felder ablehnt. |
| `prompt_cache_key`, `video_url`-Teile, `logprobs`, `logit_bias`, `parallel_tool_calls` | unverändert gesendet | Im Schema; Reasoning-Modelle lehnen manche davon selbst ab. |
| IDs ohne `chatcmpl-`, `service_tier` in Antworten, `usage.prompt_tokens_details.audio_tokens` | Extras und rohe Usage | Bleiben für Chat-Apps erhalten. |
| Fehler in OpenAIs Hülle mit dem `code` von Ark und einem HTTP-artigen `type`, die Request-ID am Ende der Meldung | `KppError` | Die Art folgt dem Status: 401 ist ein abgelehnter Schlüssel (`errors/recorded-*-api-key`). |
| `GET /models` mit `name`, `version`, `domain`, `token_limits`, `modalities` und `features` von Ark, ohne `owned_by` | `ModelList` | Braucht einen Schlüssel. Sie listet Basismodellversionen, nicht die Endpunkte des Kontos (`ep-…`), daher ist die Liste unvollständig (`models/list-doc`). |

Die Embeddings von Ark bedienen nur `/embeddings/multimodal`, das einen Vektor für die ganze Eingabe liefert, daher hat der Anbieter keinen Embeddings-Dialekt. Seine Endpunkte für Responses und Anthropic Messages werden nicht genutzt, und es gibt keine Token-Zählungen. BytePlus ModelArk bietet dieselbe API unter `https://ark.ap-southeast.bytepluses.com/api/v3` an, mit eigenen Schlüsseln und Modell-IDs, über die Basis-URL.
