---
title: Responses-Anbieter
description: Wie der Responses-Codec seine Anfragen an jeden Anbieter dieses Formats anpasst, und was jeder Anbieter ergänzt.
order: 7
nav: Responses-Anbieter
---

Andere Anbieter als OpenAI sprechen [OpenAI Responses](openai-responses.md) mit eigenen Abweichungen. Schlagen Sie hier nach, wie der Codec jede Anfrage an einen Anbieter anpasst und was jeder Anbieter ergänzt, bevor Sie einen Anbieter hinzufügen oder sein Profil ändern.

Andere Anbieter als OpenAI, die Responses bereitstellen, zeichnen in `fixtures/openai_responses/providers/<id>/` auf ([Fixtures](fixtures.md)). Ihre zusätzlichen Felder folgen den Regeln von [OpenAI Responses](openai-responses.md); diese Seite nennt, was jeder Anbieter hinzufügt.

Jeder Anbieter in `PROVIDERS` nennt in seinem Feld `responses` ein `kaeso_codecs::openai_responses::ResponsesProfile`, und das Gateway übergibt es mit `EgressCtx::with_responses_profile` dem Encoder. `ResponsesProfile::OPENAI`, der Standard, sendet Anfragen so, wie die App sie geschrieben hat, nur ohne verschlüsseltes Reasoning, das [nicht von OpenAI sein kann](reasoning.md#versiegeltes-reasoning). `ResponsesProfile::compatible(name)` unterscheidet sich in `tool_namespaces: false` ([Tool-Namespaces](cross-format.md#tool-namespaces)), `custom_tools: false` ([Freiform-Tools](cross-format.md#freiform-tools)) und `stores_responses: false`, da nur von OpenAI bekannt ist, dass es Antworten für `previous_response_id` aufbewahrt; eigene Anbieter bekommen `compatible`, da nur OpenAI Namespaces und Freiform-Tools dokumentiert, mit `openai_items()`.

| Einstellung | Was der Encoder tut |
|---|---|
| `xai_web_search()` | Sendet die gehostete Suche als `web_search`-Tool von xAI ([gehostete Websuche](hosted-web-search.md)). |
| `without_null_reasoning_content()` | Lässt ein ausdrückliches `content: null` eines Reasoning-Items weg, das die App zurücksendet. |
| `tool_schema_root(root)` | Führt eine Union an der Wurzel eines Funktions-Tools, die der Anbieter nicht annimmt, zu einem Objekt-Schema zusammen; `ToolSchemaRoot::ObjectUnions` behält eine Union eingebetteter Objekte ([Tool-Schemas mit Union-Wurzel](cross-format.md#tool-schemas-mit-union-wurzel)). |
| `without_openai_encrypted_reasoning()` | Lässt Reasoning-Items weg, die die App mit OpenAIs `encrypted_content` zurücksendet. Er ist ein Fernet-Token ([Fernet-Spezifikation](https://github.com/fernet/spec/blob/master/Spec.md)) und beginnt daher mit `gAAAAA`, wie in jeder Aufnahme von OpenAI in `fixtures/openai_responses/`. Ein Modell ohne Familie im Katalog erreicht die Apps dann auch [ohne Siegel](reasoning.md#versiegeltes-reasoning), die Einstellung ist also nur für einen Anbieter, der selbst nichts Ähnliches schreibt. |
| `without_encrypted_reasoning()` | Lässt Reasoning-Items mit jeglichem `encrypted_content` weg. Für vLLM, das jeden ablehnt, für Hetzner und für Server, hinter denen vLLM laufen kann. Schließt `without_openai_encrypted_reasoning()` ein. |
| `with_readable_reasoning()` | Sendet den Text oder die Zusammenfassung eines Reasoning-Items, das wegen seines `encrypted_content` wegfällt, als einen Teil seines `content`. Für lokale Server und Hetzner. |
| `reasoning_needs_text()` | Sendet die Zusammenfassung eines Reasoning-Items ohne Text in seinem `content` dort und lässt das Item weg, in `kaeso-left-out` genannt, wenn es beides nicht hat. Für llama.cpp und Jan, die ein solches ablehnen. |
| `without_hosted_tools()` | Lässt ein gehostetes `web_search` weg, wie bei Chat Completions ([weggelassene Tools](cross-format.md#weggelassene-tools)), und lehnt jedes andere gehostete Tool, etwa `file_search`, vor dem Senden ab. Für einen Anbieter, der sie stillschweigend ignoriert. |
| `openai_items()` | Sendet `compaction`-, `context_compaction`-, `compaction_trigger`- und `image_generation_call`-Items so, wie die App sie geschrieben hat. Für einen eigenen Anbieter, der OpenAI hinter einem Proxy sein kann; andere bekommen stattdessen eine Nachricht ([zusammengefasste Gespräche und erzeugte Bilder](codex.md#zusammengefasste-gespräche-und-erzeugte-bilder)). Auch sein Reasoning geht in beide Richtungen so, wie es geschrieben wurde, [ohne Siegel](reasoning.md#versiegeltes-reasoning). |
| `loose_tools(prefixes)` | Sendet die Funktions-Tools eines Modells, dessen ID mit einem davon beginnt, mit `strict: false` und nennt jedes in `kaeso-adapted`. Für ein Modell, das strikte Tools ablehnt. |

## SpaceX

Quellen: die [Responses-Referenz](https://docs.x.ai/developers/rest-api-reference/inference/responses) und der [Vergleich mit Chat Completions](https://docs.x.ai/developers/model-capabilities/text/comparison) von xAI, gelesen am 2026-10-19, und die Live-Aufzeichnungen in `fixtures/openai_responses/providers/xai/`. Responses ist der `generation`-Dialekt von SpaceX.

| SpaceX-Feld | KPP | Hinweise |
|---|---|---|
| `reasoning`-Items mit `summary` und `encrypted_content`, das `grok-4.3` immer sendet | wie bei OpenAI | Ein `encrypted_content`, das ein anderer Anbieter geschrieben hat, lehnt SpaceX mit einem 400 `invalid-argument` ab (`errors/recorded-reasoning-encrypted.json`, für den von OpenAI). Der Verlauf einer App sagt nicht, welcher Anbieter ein Item geschrieben hat, daher werden Items ohne das [Siegel](reasoning.md#versiegeltes-reasoning) von SpaceX weggelassen, etwa wenn ein Codex-Thread von GPT zu Grok wechselt. |
| `web_search_call`-Items, `url_citation`-Annotationen | wie bei OpenAI | |
| `namespace`-Tools (Anfrage) | zu Funktions-Tools umbenannt | SpaceX lehnt sie mit 422 ab (`unknown variant namespace`); sein Profil ist `compatible` ([Tool-Namespaces](cross-format.md#tool-namespaces)). |
| `custom`-Tools (Anfrage) | Funktions-Tools mit einem String-Argument, `input` | SpaceX lehnt sie mit 422 ab (`unknown variant custom`, live von Codex am 2026-12-02 gesehen); sein Profil ist `compatible` ([Freiform-Tools](cross-format.md#freiform-tools)). |
| `web_search`-Tool (Anfrage) | das Tool von xAI (`xai_web_search()`) | SpaceX lehnt `external_web_access` ab (`Argument not supported: external_web_access`) und sucht immer live ([gehostete Websuche](hosted-web-search.md)). |
| Tool-Parameter mit einer Union an der Wurzel, deren Zweige nicht alle eingebettete Objekte sind, oder mit `allOf` an der Wurzel (Anfrage) | ein Objekt-Schema (`tool_schema_root(ToolSchemaRoot::ObjectUnions)`) | SpaceX lehnt sie mit `invalid_client_tool_schema` ab ([Tool-Schemas mit Union-Wurzel](cross-format.md#tool-schemas-mit-union-wurzel)). |
| `content: null` an einem zurückgesendeten `reasoning`-Item (Anfrage) | weggelassen (`without_null_reasoning_content()`) | Codex sendet seine früheren Reasoning-Items so zurück. Mit dem `null` kann SpaceX den `encrypted_content` des Items nicht lesen (`Could not decode the compaction blob`). |
| `usage.num_sources_used`, `num_server_side_tools_used`, `server_side_tool_usage_details`, `cost_in_usd_ticks`, `context_details` | `raw` der Nutzung | Responses-Apps erhalten sie zurück; die Token-Zahlen sind wie bei OpenAI typisiert. |
| Typen von Input-Items (Anfrage) | nur `XAI_INPUT_ITEMS` (`xai_input_items()`) | SpaceX lehnt jeden anderen Typ mit einem 422 ab, der die angenommenen auflistet (`errors/recorded-codex-agent-message.json`), und nimmt auch `custom_tool_call_output` an, das diese Liste auslässt (`responses/recorded-codex-gpt-history.json`). `additional_tools`-Items werden zu Tools der Anfrage oder fallen weg ([Tools von Codex im Gesprächsverlauf](codex.md#tools-im-gesprächsverlauf)). Codex' `agent_message` und ein `function_call_output` ohne `call_id` werden zu Nachrichten, `custom_tool_call`, `local_shell_call` und ihre Ausgaben zu einem Funktionsaufruf und seiner Ausgabe ([Tool-Verlauf von Codex](codex.md#tool-verlauf)), ebenso die Items der [Tool-Suche von Codex](codex.md#tool-suche). Ein `compaction`-Item, das OpenAI verschlüsselt hat, wird eine Nachricht ([zusammengefasste Gespräche und erzeugte Bilder](codex.md#zusammengefasste-gespräche-und-erzeugte-bilder)); jeder andere Typ ist vor dem Senden `Unsupported`. |
| `tool_choice` in einer Anfrage ohne Tools (Anfrage) | weggelassen | SpaceX lehnt es ab (`A tool_choice was set on the request but no tools were specified`), wie es die Hilfsaufrufe von Codex senden ([weggelassene Tools](cross-format.md#weggelassene-tools)). |
| `presence_penalty` (Anfrage) | Extras | SpaceX ignoriert es und gibt `0.0` zurück. |
| `max_output_tokens` (Anfrage) | `sampling.max_output_tokens` | SpaceX wendet es nur auf die sichtbare Ausgabe an, nicht auf Reasoning-Token (Responses-Referenz), wie bei [Chat Completions](openai-chat-model-makers.md#spacex). Bei Grok 5 [zählt es auch Reasoning und Tool-Aufrufe](https://docs.grok.com/developers/model-capabilities/text/best-practices#output-length), daher reserviert das Gateway das Limit, das eine Anfrage verlangt (`REASONING_WITHIN_OUTPUT_LIMIT`). Auf Anfragen mit serverseitigen Tools oder Dateien [wendet SpaceX es nicht an](https://docs.grok.com/developers/grok-5-beta#important-details); für sie und für Anfragen, die eine bei SpaceX gespeicherte Unterhaltung fortsetzen, reserviert das Gateway das Ausgabelimit des Modells. |
| `{"error": "<message>"}` | `KppError` | Siehe die [Fehlertabelle](openai-responses.md#fehler-errorresponse). |

## Hetzner

Quellen: Hetzners Seite zur [Kompatibilität](https://docs.hetzner.com/ai/inference-api/api-usage/compatibility/), gelesen am 2026-12-23, und die Live-Aufnahmen in `fixtures/openai_responses/providers/hetzner/`. Ein Hetzner-Modell wird als Responses gesendet, wenn sein Wert **Sendet als** das sagt; Hetzners `generation`-Dialekt ist Chat Completions ([warum](openai-chat-inference-clouds.md#hetzner)). Sein Profil ist `compatible` mit `without_hosted_tools()`, `without_encrypted_reasoning()`, `with_readable_reasoning()` und `loose_tools(["Aleph-Alpha/"])`.

| Hetzner-Feld | KPP | Hinweise |
|---|---|---|
| `reasoning`-Items mit `content` (`reasoning_text`), leerer `summary` und ohne `encrypted_content` | wie die von OpenAI | Hetzner liest `content` und `summary` eines zurückgesendeten Items und beantwortet `encrypted_content` mit 400 (`errors/recorded-encrypted-reasoning`). |
| gehostete Tools (Anfrage) | weggelassen oder abgelehnt (`without_hosted_tools()`) | Hetzner antwortet mit 200 und ignoriert sie. |
| `previous_response_id` (Anfrage) | — | Hetzner speichert nichts und antwortet mit 404 (`errors/recorded-previous-response`). |
| `background: true` (Anfrage) | Extras | Hetzner antwortet mit 400. |
| `POST /v1/responses/input_tokens` | — | Hetzner antwortet mit 404; Kaeso zählt unter `/v1/messages/count_tokens`. |

## Vercel

Quellen: Vercels Seiten zur [OpenAI Responses API](https://vercel.com/docs/ai-gateway/sdks-and-apis/responses), gelesen am 2026-10-29, und die Live-Aufzeichnungen in `fixtures/openai_responses/providers/vercel/`. Ein Vercel-Modell wird als Responses gesendet, wenn sein Wert **Sendet als** das sagt; Vercels `generation`-Dialekt ist Chat Completions. Sein Profil ist `compatible`.

| Vercel-Feld | KPP | Hinweise |
|---|---|---|
| Ereignisse `response.reasoning.delta` und `response.reasoning.done` | wie `response.reasoning_text.delta` und `response.reasoning_text.done` | Vercels Namen für OpenAIs Ereignisse zum Reasoning-Text, mit denselben Feldern; Responses-Apps erhalten sie so, wie Vercel sie geschickt hat, andere Dialekte erhalten das Reasoning (`streams/recorded-reasoning-stream`). |
| `reasoning`-Items mit `content` (`reasoning_text`) und ohne `encrypted_content` | wie bei OpenAI | Die Modelle von OpenAI fügen `encrypted_content` hinzu, wenn die Anfrage danach fragt (`responses/recorded-gpt-reasoning-encrypted`). |
| `provider_metadata` an der Antwort, `usage.input_tokens_details.cache_write_tokens` | Extras, `raw` der Nutzung | Wie bei Chat Completions. |
| `POST /v1/responses/input_tokens` | — | Vercel antwortet mit 404, und Kaeso schätzt die Token-Zählung für Vercel-Modelle selbst, ohne etwas zu senden. |
| Fehler | `KppError` | OpenAIs Hülle mit Vercels eigenem `type`, wie bei [Chat Completions](openai-chat-gateways.md#vercel). |
