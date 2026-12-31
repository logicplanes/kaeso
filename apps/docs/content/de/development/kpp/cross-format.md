---
title: Formatwechsel
description: Die Regeln, denen die Codecs folgen, wenn eine Anfrage oder Antwort das API-Format wechselt, und ihre Gründe.
order: 2
---

Eine App kann ein API-Format sprechen, während der Anbieter ein anderes spricht. Für diesen Fall gelten die folgenden Regeln der Codecs, jeweils mit ihrem Grund. Eine Anfrage, die in ihrem eigenen Format bleibt, wird exakt reproduziert, und keine dieser Regeln greift.

| Daten aus einem anderen Format | In einer Anfrage | In einer Antwort |
| --- | --- | --- |
| Extras-Felder | `Unsupported`, außer sie stehen auf der [Allowlist](#extras), sind [neutral](sampling.md#neutrale-werte) oder der [Name eines Teilnehmers](openai-chat.md#namen-von-teilnehmern) einer Chat-Nachricht | Weggelassen |
| Unbekannte Blöcke, Tools und Tool-Auswahlen | `Unsupported`, außer [Tool-Namespaces](#tool-namespaces), [Tool-Suche](#tool-suche), [gehosteter Websuche](hosted-web-search.md) und dem [Tool-Verlauf von Codex](#tool-verlauf-von-codex) | Unbekannte Blöcke weggelassen, außer Websuchen |
| Zitate | `Unsupported` | Weggelassen |
| Datei-IDs eines Anbieters | `Unsupported`, außer der Zielanbieter hat sie ausgegeben | — |
| Lesbares Reasoning | Weggelassen; der [Reasoning-Blob](reasoning.md#reasoning-blobs) stellt es beim Ursprung wieder her | In der Reasoning-Form der App gezeigt, wo sie eine hat |
| Opakes Reasoning | Nur an den Dialekt und Anbieter zurückgespielt, die es ausgegeben haben | In einen Reasoning-Blob verpackt |
| Cache-Hinweise | Weggelassen, wo das Ziel selbst cacht | — |
| Audio und Video | Gesendet, wo Format und Anbieter des Ziels sie nehmen, sonst `Unsupported` ([Audio und Video](media.md#audio-und-video)) | Weggelassen, wo das Format der App sie nicht tragen kann |
| Audio- und Bildausgabe | Verlangt, wo das Ziel sie schreibt, sonst `Unsupported` ([Audio- und Bildantworten](media.md#audio--und-bildantworten)) | Audio für Chat- und Gemini-Apps, Bilder für Gemini-Apps; sonst weggelassen |
| Sampling-Einstellungen, die das Ziel nicht hat | `Unsupported`, außer eine Penalty von 0 ([neutrale Werte](sampling.md#neutrale-werte)) | — |
| Stoppgründe, die das Format der App nicht hat | — | Der nächstliegende, den es hat |
| Abgeschaltetes Thinking für ein Modell, das immer Reasoning nutzt | Die niedrigste Aufwandsstufe des Modells, genannt in `kaeso-adapted` ([Modelle, die immer Reasoning nutzen](reasoning.md#modelle-die-immer-reasoning-nutzen)) | — |
| Entscheidungsanfragen und Antworten | Abgebildet oder abgelehnt, wie [Entscheidungen über Formate hinweg](decisions-across-formats.md) beschreibt | Ebenso abgebildet |

## Anfragen

`cross::check_foreign` durchläuft eine Anfrage und lehnt mit `Unsupported` ab, was das Ziel nicht verwenden kann:

- **Extras-Felder aus einem anderen Dialekt**, außer das Feld steht auf der [Allowlist](#extras) oder darf aufgrund seines Werts das Format wechseln (`cross::is_droppable_value`). Extras, die Felder, aber keinen Ursprung haben, werden stattdessen mit `InvalidRequest` abgelehnt, weil niemand sie zurückschreiben könnte.
- **Unbekannte Blöcke, Tools und Tool-Auswahlen aus einem anderen Dialekt.** Ein unbekannter Block ohne `type`, aber mit `role` enthält eine ganze Nachricht, etwa eine `function`-Nachricht von OpenAI Chat. Die Ablehnung nennt ihn `` `<role>` message `` und fügt den Hinweis „Remove the message, or send the request to a model served through its original format.“ hinzu.
- **Datei-IDs eines Anbieters**, die der Zielanbieter nicht auflösen kann ([Dateien](#dateien)).
- **Zitate aus einem anderen Dialekt:** Kein Ziel dokumentiert, was Zitate in früheren Runden bewirken, und die Formate lassen sich nicht aufeinander abbilden.

Nicht abgelehnt wird, was die Encoder stattdessen weglassen: Reasoning-Blöcke, die das Ziel nicht zurückspielen kann ([Reasoning](reasoning.md)), und Cache-Hinweise, wo das Ziel selbst cacht ([Cache-Hinweise](#cache-hinweise)).

`check()` lehnt auch ab, was ein Ziel überhaupt nicht ausdrücken kann. Anthropic braucht `max_tokens`, daher ist eine Generierungsanfrage ohne `sampling.max_output_tokens` dort `InvalidRequest` und nennt das Feld der App für das Limit, statt einen erfundenen Wert zu bekommen.

Eine Ablehnung nennt das Feld, das die App gesendet hat, nie das des Ziels. Sie nennt es in `param` und beim Ausgabelimit auch in der Meldung. `cross::app_field` liest den Ursprung der Anfrage und bei OpenAI Chat, welches von `max_completion_tokens` und `max_tokens` sie enthielt; hat die App beide gesendet, wählt es `max_completion_tokens`. Die Namen folgen dem Format der App:

| Abgelehnte Einstellung | Aus Anthropic | Aus Chat | Aus Responses |
| --- | --- | --- | --- |
| Ein Ausgabelimit unter 16, für OpenAI Responses | `max_tokens` | `max_completion_tokens` oder `max_tokens` | |
| Ein fehlendes Ausgabelimit, für Anthropic | | `max_completion_tokens` | `max_output_tokens` |
| Stoppsequenzen | `stop_sequences` | `stop` | |
| Das Ausgabeformat | `output_config.format` | `response_format` | `text.format` |
| Der Reasoning-Aufwand | `output_config.effort` | `reasoning_effort` | `reasoning.effort` |
| Andere Reasoning-Einstellungen | `thinking` | `reasoning_effort` | `reasoning` |

Eine im Code gebaute Anfrage ohne Ursprung bekommt die Namen des Ziels. Inhalte werden nach ihrer Stelle in KPP benannt (`messages[i].blocks[j]`, `system[i]`, `tools[i]`).

Das veraltete Function Calling von OpenAI Chat übersteht den Round Trip innerhalb von Chat und wechselt in keinen anderen Dialekt. Legacy-Aufrufe haben keine Aufruf-IDs, daher sind sie keine KPP-Tool-Aufrufe:

- `functions` und `function_call` auf oberster Ebene sind Extras der Anfrage. Eine Ablehnung lautet etwa: `` `functions` comes from an OpenAI Chat Completions request and has no equivalent in Anthropic Messages. Remove it, or send the request to a model served through its original format. ``;
- das `function_call` einer Assistentennachricht ist ein Extra der Nachricht und wird als `messages[i].function_call` abgelehnt;
- eine `function`-Nachricht wird zu einer Benutzernachricht mit einem unbekannten Block und als `` `function` message `` abgelehnt.

## Antworten

Antworten fließen von einem Anbieter zu einer App, und eine fertige, bereits bezahlte Antwort abzulehnen wäre schlimmer, als weniger davon zu zeigen. Daten eines anderen Dialekts werden daher in dieser Rangfolge behandelt (`cross::reply_policy`, `cross::reasoning_reply_policy`):

1. **Abgebildet**, wo der Dialekt der App sie darstellen kann. Reasoning eines anderen Dialekts wird zu einem Reasoning-Item von OpenAI Responses oder einem Anthropic-`thinking`-Block. Der Originalblock wird in einen [Reasoning-Blob](reasoning.md#reasoning-blobs) verpackt, den die App unverändert zurücksendet.
2. **Weggelassen**, wo er das nicht kann. In Streams treten [Keepalive](#keepalives)-Frames an ihre Stelle, damit die Verbindung nie verstummt. Das betrifft Reasoning für Apps von OpenAI Chat (das Gateway [bewahrt es](reasoning.md#vom-gateway-aufbewahrtes-reasoning) zwischen den Runden auf), unbekannte Blöcke und Stream-Extras aus einem anderen Dialekt, fremde Zitate und Extras.

Das Gateway protokolliert die KPP-Antwort vollständig, daher geht in Kaesos Aufzeichnungen nichts verloren. Die Anfrageseite lehnt fremde Server-Tools, Zitate und ähnliche Features ab. Unbekannte Blöcke, Zitate und Extras erreichen einen anderen Dialekt daher nur, wenn der Anbieter etwas sendet, worum die Anfrage nicht gebeten hat.

Stoppgründe, die das Format der App nicht kennt, werden auf den nächstliegenden abgebildet, den es kennt; die Mapping-Seite jedes Dialekts listet sie auf. Eine Ausgabe, die abbrach oder nicht zu ihrem Schema passt, gilt nie als fertig, weil die App weder ihren Text verwenden noch ihre Tool-Aufrufe ausführen darf (`cross::stopped_broken`): Claudes `schema_enforcement_failed`, Geminis `MALFORMED_FUNCTION_CALL`, `MALFORMED_RESPONSE`, `UNEXPECTED_TOOL_CALL`, `TOO_MANY_TOOL_CALLS` und `MISSING_THOUGHT_SIGNATURE` sowie `malformed_tool_use` und `malformed_model_output` von Converse. OpenAI-Apps lesen sie als am Ausgabelimit abgeschnittene Antwort, wie in [Anthropics eigener OpenAI-Kompatibilität](https://platform.claude.com/docs/en/build-with-claude/structured-outputs/troubleshooting).

## Extras

Extras aus Dialekt A werden nur in Dialekt A zurückgeschrieben. `check()` eines anderen Dialekts lehnt sie mit `Unsupported` ab und nennt das Feld. Ein Feld auf der Allowlist unten wird stattdessen weggelassen. Die Allowlist enthält nur Felder, die bekanntermaßen nicht ändern, was das Modell schreibt, etwa Beta-Header und Hinweise zur Auflösung.

Ein Eintrag ist nur erlaubt, wenn bekannt ist, dass das Feld keinen Einfluss auf die Ausgabe des Modells hat. Jeder Eintrag braucht eine Begründung in einer Zeile und die Fixture, die zeigt, dass ein echter Client das Feld sendet.

Einträge haben einen Geltungsbereich (`cross::EXTRAS_ALLOWLIST`): Ein Schlüssel ist nur dort erlaubt, wo er steht. Die Geltungsbereiche sind `request`, `message`, `tool`, `output`, `reasoning` und die Blockarten `text`, `image`, `document`, `audio`, `video`, `tool_call`, `tool_result` und `refusal`. Header sind Schlüssel `header:<name>` im Bereich `request`.

Die Fixture-Pfade in diesen Tabellen sind relativ zu `crates/kaeso-codecs/fixtures/`.

### Allowlist

| Schlüssel | Bereich und Ursprung | Begründung | Fixture / Client |
| --- | --- | --- | --- |
| `header:anthropic-beta` | request, aus `anthropic_messages` | Beta-Header schalten nur Funktionen des Anbieters frei. Eine Funktion, die eine Anfrage wirklich nutzt, erscheint als Feld oder Block im Body und wird dort für sich geprüft. | Claude Code sendet bei jeder Anfrage `claude-code-20250219,interleaved-thinking-…` und weitere Betas; `anthropic_messages/requests/claude-code-mid-conversation-system.headers.json`, `anthropic_messages/requests/thinking-interleaved-tools.headers.json` |
| `header:anthropic-version` | request, aus `anthropic_messages` | Versionierung des Anthropic-Wire-Formats; anderswo bedeutungslos. Ein Wert gleich der festgelegten Version wird gar nicht gespeichert ([die Anthropic-Version](anthropic-messages.md#die-anthropic-version)). | Anthropic-SDKs |
| `header:openai-beta` | request, aus `openai_chat`, `openai_responses`, `openai_embeddings`, `openai_decisions` | Wie `anthropic-beta`. | Codex sendet `OpenAI-Beta: responses=experimental` |
| `cache_control` | request, aus `anthropic_messages` | Automatisches Prompt-Caching auf oberster Ebene. Cache-Hinweise sind Hinweise ([Cache-Hinweise](#cache-hinweise)). | `anthropic_messages/requests/system-string-multi-turn.json`, `explicit-nulls.json` |
| `eager_input_streaming` | tool, aus `anthropic_messages` | Entscheidet nur, ob Claude die Argumente des Tools streamt, während es sie schreibt (feingranulares Tool-Streaming); die Argumente sind dieselben, und andere Formate streamen wie gewohnt. Kaeso setzt es selbst an den Tools gestreamter Anfragen aus anderen Formaten ([Messages-Anbieter](anthropic-messages-providers.md)). | Claude Code sendet es an den Tools von MCP-Servern, die sich während einer Sitzung verbinden; `anthropic_messages/requests/claude-code-inline-tools.json` |
| `display` (`thinking.display`) | reasoning, aus `anthropic_messages` | Steuert nur, ob Thinking-Text zurückkommt (`summarized` oder `omitted`). OpenAI Responses bekommt stattdessen `reasoning.summary: "auto"`, außer der Wert ist `omitted` ([lesbares Reasoning und Zusammenfassungen](reasoning.md#lesbares-reasoning-und-zusammenfassungen)). | `anthropic_messages/requests/thinking-display-omitted.json`, `thinking-adaptive-effort.json` |
| `image_url.detail` | image, aus `openai_chat` | Hinweis zur Bildauflösung (`low`, `high`, `auto`): Er ändert die Token-Kosten des Bildes, nicht die Frage. OpenAI Responses erhält ihn als `detail`; Ziele ohne ihn wählen ihre Auflösung selbst. | `openai_chat/requests/image-base64-detail.json` |
| `image_url.dimensions` | image, aus `openai_chat` | Grok Build (früher Cursor) hält dort die Größe eines angehängten Bilds fest, etwa `{"width": 0, "height": 0}`. Das Modell sieht das Bild selbst. | `openai_chat/requests/grok-build-image-attachment.json` |
| `file.filename` | document, aus `openai_chat` | Der Dateiname, den OpenAI neben eingebettetem `file_data` verlangt. Metadaten, keine Anweisung. | `openai_chat/requests/file-pdf-data.json` |
| `prompt_cache_key` | request, aus `openai_chat` | Leitet Anfragen zu einem Prompt-Cache. Wird an OpenAI Responses weitergegeben, deren Anbieter ebenfalls danach leiten, und sonst weggelassen ([Cache-Hinweise](#cache-hinweise)). | `openai_chat/requests/all-params-sdk.json` |
| `prompt_cache_key` | request, aus `openai_responses` | Leitet Anfragen zu einem Prompt-Cache. Wird an Chat Completions weitergegeben und sonst weggelassen ([Cache-Hinweise](#cache-hinweise)). Ein Chat-Completions-Anbieter, dessen Profil `without_cache_key()` hat, etwa Groq, erhält ihn nicht; `kaeso-left-out` nennt ihn ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)). | `openai_responses/requests/sampling-and-ids.json` |
| `model_id` | nur Assistenten-Nachrichten, aus `openai_chat` | Das Modell, das eine wiederholte Assistenten-Nachricht geschrieben hat; die Grok Build TUI (früher Grok CLI) hält es in ihrem eigenen Verlauf fest. Buchführung, die das Modell nie liest; ein protokollierter Anfrage-Body behält sie. Es ist der einzige Schlüssel von `cross::CHAT_ASSISTANT_BOOKKEEPING`, den Chat-Anbieter nur mit `with_message_bookkeeping()` erhalten ([Chat-Anbieter](openai-chat-providers.md)); auf jeder anderen Nachricht wird eine Anfrage an ein anderes Format abgelehnt; Chat-Anbieter erhalten ihn wie gesendet. | Die Grok Build TUI sendet es bei jeder wiederholten Assistenten-Nachricht; `openai_chat/requests/grok-cli-model-id.json` |
| `client_metadata` | request, aus `openai_responses` | Metadaten der Anfrage: Turn- und Thread-IDs, W3C-Trace-Kontext und `x-codex-turn-metadata`. Sie erreichen das Modell nie, und ein protokollierter Anfrage-Body behält sie. | Codex sendet sie bei jedem Zug; `openai_responses/requests/codex-namespace-tools.json` |
| `detail` (an `input_image`; Responses hält `auto` als Form-Markierung) | image, aus `openai_responses`, `openai_decisions` | Hinweis zur Bildauflösung, wie `image_url.detail` bei Chat, als das er Chat Completions erreicht, außer `original`, das Chat nicht annimmt. `input_file.detail` (PDF-Darstellung) steht **nicht** auf der Allowlist. | `openai_responses/requests/image-base64-file-id.json` |
| `response`, `responseJsonSchema` | tool, aus `gemini` | Beschreiben den Rückgabewert der Funktion der App, den die App liest, nicht das Modell; das Modell ruft die Funktion ohne sie auf. Weggelassen und in `kaeso-left-out` so genannt, wie die App sie schreibt, etwa google-genais `tools[0].functionDeclarations[0].response_json_schema`. | google-genai deklariert jede Python-Funktion, die es automatisch aufruft, mit `response_json_schema` (`gemini/requests/sdk-automatic-function-calling.json`), und eine mit `from_callable_with_api_option` gebaute mit `response` (`gemini/requests/sdk-function-response-schema.json`) |
| `resolution` | image, video, aus `gemini_decisions` | Hinweis zur Auflösung, wie `detail`; `low` und `high` wechseln als `detail` zu OpenAI Decisions ([Entscheidungen](decisions-across-formats.md)). | `gemini_decisions/requests/image.json` |
| `prompt_cache_key`, `prompt_cache_options`, `safety_identifier` | request, aus `openai_decisions` | Hinweise, typisiert als `DecideRequest.cache` und `user` ([Entscheidungen](decisions-across-formats.md)); die Einträge decken Formen ab, die KPP nicht typisiert. | `openai_decisions/requests/cache.json` |
| `phase` (an Assistentennachrichten: `commentary`, `final_answer`) | message, aus `openai_responses` | Kennzeichnet eine Assistentennachricht als Vorrede oder als endgültige Antwort, damit OpenAI sie beim erneuten Abspielen des Zugs unterscheiden kann. Der Text ist in beiden Fällen derselbe, und andere Formate haben keine solche Kennzeichnung. | Codex sendet die Nachrichten von GPT-6 damit zurück; ein Thread, der zu einem anderen Modell wechselt, trägt sie mit; `openai_responses/requests/codex-model-switch.json` |

### Bedingte Einträge

Diese Felder wechseln das Format nur mit den Werten unten (`cross::is_droppable_value` und die Regel pro Nachricht in `cross::check_foreign`); jeder andere Wert bleibt `Unsupported`.

| Schlüssel | Bereich und Ursprung | Bedingung und Begründung | Fixture / Client |
| --- | --- | --- | --- |
| `context_management` | request, aus `anthropic_messages` | Enthält nur `edits` mit mindestens einem Edit, und jeder Edit ist `clear_thinking_*`. Das Löschen von Thinking-Blöcken entscheidet nur, welche früheren Anthropic-`thinking`-Blöcke das Modell sieht, und diese erreichen nie einen anderen Dialekt ([Reasoning](reasoning.md)). | Claude Code 2.1.296 sendet bei jeder Anfrage `{"edits": [{"type": "clear_thinking_20251015", "keep": "all"}]}`; `anthropic_messages/requests/claude-code-mid-conversation-system.json` |
| `text.verbosity` | request, aus `openai_responses` | `low` oder `high` (`medium` ist eine Form-Markierung). Ein Hinweis zur Ausgabelänge ([Feldklassen](index.md#feldklassen)): Ein Chat-Completions-Ziel, dessen Profil `verbosity` annimmt, bekommt ihn dort ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)); Anthropic und andere Chat-Completions-Ziele haben keine Entsprechung, daher wird er weggelassen und in `kaeso-left-out` genannt. | Codex sendet `low` für GPT-Modelle und behält es, wenn ein Thread das Modell wechselt; `openai_responses/requests/multi-turn-roles.json` |
| `output_config` | message (`role: "system"`), aus `anthropic_messages` | `{}` oder nur `effort`, gleich dem `output_config.effort` der Anfrage. Den Aufwand der Anfrage zu wiederholen ändert nichts. | Claude Code 2.1.296 wiederholt den Aufwand der Anfrage in seiner Systemnachricht mitten in der Unterhaltung; dieselbe Fixture |
| `prompt_cache_retention`, `prompt_cache_options` | request, aus `openai_chat` und `openai_responses` | Nur gegenüber Anthropic, wo sie festlegen, wie lange der Cache gehalten wird ([Cache-Hinweise](#cache-hinweise)); jedes andere Ziel lehnt sie weiterhin ab. | `openai_chat/requests/prompt-cache-breakpoint.json`, `openai_responses/requests/item-reference-breakpoint.json` |
| `providerOptions` | image, aus `openai_chat` | Nur `{"cursor": …}`: Grok Build hält dort den Medientyp eines angehängten Bilds für sein eigenes Backend fest, den die Data-URL ebenfalls trägt. Optionen für alles andere bleiben `Unsupported`. | `openai_chat/requests/grok-build-image-attachment.json` |

## Tool-Namespaces

Ein `namespace`-Tool von OpenAI Responses fasst Funktions-Tools unter einem Namen zusammen. Codex gruppiert so seine eigenen Tools und die Tools jedes MCP-Servers und sendet einen Aufruf eines solchen Tools als `function_call` mit `namespace`. OpenAI bekommt Namespaces unverändert. Jedes andere Ziel bekommt einfache Funktions-Tools: Anthropic, Chat Completions und die Responses-API von SpaceX, die Namespaces mit 422 ablehnt.

- **Tools.** Jedes Tool eines Namespace wird zu einem Funktions-Tool namens `<namespace>__<name>`, etwa `mcp__docs__search`. Die Beschreibung des Namespace steht nur vor der eigenen Beschreibung seines ersten Tools, getrennt durch eine Leerzeile; die anderen Tools behalten ihre eigene. Bei jedem Tool wiederholt, würde sie den Prompt bei MCP-Servern mit Hunderten Tools vervielfachen.
- **Aufrufe im Gespräch.** Ein `function_call` mit `namespace` bekommt denselben Namen, und sein `namespace` wird entfernt.
- **Antworten.** Eine Responses-Antwort oder ein Stream übersetzt einen Aufruf, der wie ein umbenanntes Tool heißt, zurück in `name` und `namespace`. Die Namen stammen aus der Anfrage der App (`EncodeCtx::request`), daher behält ein Aufruf ohne Namespace in der App seinen Namen.
- **Namensgrenzen.** Verletzt ein umbenanntes Tool die Regeln des Ziels für Tool-Namen, wird es danach wie jeder andere Tool-Name umgeschrieben und zurückübersetzt.
- **Abgelehnt.** Ein Namespace mit anderen Schlüsseln als `type`, `name`, `description` und `tools`, ein Tool darin, das keine Funktion ist, ein Feld an einem solchen Tool, das nur Responses kennt, etwa `defer_loading`, und ein umbenannter Name, den schon ein anderes Tool trägt.

`ResponsesProfile::tool_namespaces` sagt, ob ein Responses-Ziel Namespaces annimmt; nur `ResponsesProfile::OPENAI` tut das. `EgressCtx::with_tool_namespaces` überschreibt es für eine Anfrage.

## Freiform-Tools

Ein `custom`-Tool von OpenAI Responses nimmt freien Text statt JSON-Argumenten an, in einem optionalen `format`: einer `grammar` in Lark oder als regulärer Ausdruck, oder `text`. Codex sendet sein Tool `apply_patch` so, wenn sein Modellkatalog `apply_patch_tool_type: "freeform"` angibt. OpenAI bekommt diese Tools unverändert. Jedes andere Ziel bekommt stattdessen ein Funktions-Tool: Anthropic, Chat Completions, Gemini, Amazon Bedrock und Responses-Anbieter wie SpaceX, das `custom` mit 422 beantwortet.

- **Tools.** Die Funktion behält den Namen des Tools und nimmt ein String-Argument an, `input`. Ihre Beschreibung ist die des Tools, dann ein Satz, der den ganzen Text in `input` verlangt, dann die Grammatik, damit das Modell die Syntax weiter kennt. Der Anbieter erzwingt die Grammatik nicht.
- **Auswahl.** `tool_choice: {type: "custom", name}` erzwingt die Funktion dieses Namens.
- **Aufrufe im Gespräch.** Ein `custom_tool_call` wird zu einem Aufruf mit dem Argument `input`, für Responses-Anbieter zu einem `function_call`-Item ([Tool-Verlauf von Codex](#tool-verlauf-von-codex)).
- **Antworten.** Eine Responses-Antwort oder ein Stream macht aus dem Aufruf einer solchen Funktion wieder ein `custom_tool_call`-Item mit dem Text aus `input` und einer `id`, die mit `ctc_` beginnt. Ein Stream sendet die Eingabe ganz, sobald der Aufruf vollständig ist: ein `response.custom_tool_call_input.delta`, dann `.done`. Argumente ohne genau einen String `input` werden so, wie sie geschrieben sind, zur Eingabe.
- **Abgelehnt.** Ein `custom`-Tool mit anderen Schlüsseln als `type`, `name`, `description` und `format`, etwa `defer_loading`, und ein `custom`-`tool_choice` mit anderen Schlüsseln als `type` und `name`.

Jedes Tool steht mit seinem Pfad, etwa `tools[1]`, im Header `kaeso-adapted` der Antwort. `ResponsesProfile::custom_tools` sagt, ob ein Responses-Ziel Freiform-Tools annimmt; nur `ResponsesProfile::OPENAI` tut das. Item und Events folgen `ResponseCustomToolCall` und `ResponseCustomToolCallInputDeltaEvent` in den SDKs von OpenAI. Fixture: `openai_responses/requests/codex-freeform-apply-patch.json`.

## Tool-Schemas mit Union-Wurzel

Anthropic, DeepSeek und SpaceX nehmen die Parameter eines Funktions-Tools nur mit einem Objekt an der Wurzel des Schemas an. Manche Apps setzen dort ein `oneOf`, `anyOf` oder `allOf`: das Tool `automation_update` von Codex Desktop (im Namespace `mcp__codex_app`), MCP-Tools aus Zods `z.union` oder `z.discriminatedUnion` und Pydantic-Modelle mit einer `Union` an der Wurzel. Für diese Ziele führt Kaeso eine solche Wurzel zu einem einzigen Objekt-Schema zusammen. Das Tool behält seinen Namen, und die Aufrufe des Modells gehen so an die App zurück, wie das Modell sie geschrieben hat; die App prüft die Argumente gegen ihr eigenes Schema.

| Ziel | Wurzel, die es annimmt | Quelle |
| --- | --- | --- |
| Anthropic | Ein Objekt mit `type: "object"` und ohne `oneOf`, `anyOf` oder `allOf` an der Wurzel | Die [Referenz der Messages API](https://platform.claude.com/docs/en/api/messages/create) gibt `input_schema` den `type` `"object"`; jedes der drei an der Wurzel beantwortet Anthropic mit 400, `input_schema does not support oneOf, allOf, or anyOf at the top level` (live von Codex Desktop am 2026-10-26 gesehen). |
| SpaceX, Responses und Chat Completions (`ToolSchemaRoot::ObjectUnions`) | Ein Objekt oder ein `oneOf` oder `anyOf`, dessen Zweige alle eingebettete Objekte sind; `allOf` nur an einer Objekt-Wurzel | xAIs [Leitfaden zu Function Calling](https://docs.x.ai/docs/guides/function-calling), Tool Schema Reference, gelesen am 2026-10-26. Live über ein Kaeso-Gateway am 2026-10-26 geprüft: `$ref`-Zweige, ein `string`-Zweig und eine `allOf`-Wurzel ohne `type: "object"` und ohne `properties` werden mit `invalid_client_tool_schema` abgelehnt; eine Union eingebetteter Objekte wird angenommen, und ein Schema mit `properties` und ohne `type` zählt für SpaceX als Objekt, an der Wurzel und in einem Zweig. |
| DeepSeek, Chat Completions (`ToolSchemaRoot::TypedObjectUnions`) | Wie bei SpaceX, mit `type: "object"` an der Wurzel | Live über ein Kaeso-Gateway am 2026-11-02 geprüft: Eine Wurzel ohne `type`, etwa `{}`, `{"properties": …}` oder ein bloßes `oneOf` oder `allOf`, beantwortet DeepSeek mit 400 `schema must be a JSON Schema of 'type: "object"', got 'type: null'`, und dieselben Wurzeln mit `type: "object"` daneben nimmt es an. |
| OpenAI und die anderen Chat-Completions-Anbieter | Unverändert | OpenAI und Mistral beantworten `automation_update` von Codex Desktop unverändert (live am 2026-10-26 gesehen), daher behalten ihre Profile `ToolSchemaRoot::AsSent`. |

Für Anthropic und DeepSeek bekommt außerdem eine Wurzel ohne `type`, etwa `{}` oder eine nur mit `properties`, `type: "object"` an erster Stelle; Anthropic beantwortet sie mit `input_schema.type: Field required`. Die Argumente eines Tools sind in jedem Format ein Objekt, daher nimmt das Schema genau das an, was es vorher annahm, und das Tool wird nicht in `kaeso-adapted` genannt.

Das Zusammenführen:

- **Varianten.** Jeder Zweig eines `oneOf` oder `anyOf` an der Wurzel ist eine Variante. Ein `$ref` in die `$defs` oder `definitions` des Schemas wird aufgelöst, ein Zweig, der selbst eine Union ist, steuert seine eigenen Zweige bei, und die eigenen Schlüsselwörter der Wurzel und jeder `allOf`-Teil gelten für jede Variante.
- **Exakte Teile.** Die Wurzel, ihre `allOf`-Teile und ein Zweig müssen alle für dieselben Argumente gelten, daher werden sie exakt kombiniert: Eine Property, die zwei von ihnen definieren, wird zu einem `allOf` beider Definitionen, ihre `required`-Listen addieren sich, und ein Teil mit `additionalProperties: false` schließt die Properties aus, die er nicht aufführt. Ihre `description`, `title` und `$comment` werden verbunden und ihre `examples` zusammen aufgeführt. `unevaluatedProperties: false` schließt das Objekt, in dem es steht, ebenso, über alle Properties, die darin definiert sind, außer `$schema` nennt Draft 7 oder älter, die dieses Schlüsselwort ignorieren. Schlüsselwörter neben einem `$ref` folgen dem Draft, den `$schema` nennt: Draft 7 und ältere ignorieren sie, 2019-09 und neuere wenden sie an.
- **Properties.** Das zusammengeführte Objekt hat die Properties aller Varianten. Eine Property, die sich zwischen Varianten unterscheidet, wird zu einem `anyOf` ihrer Formen; `enum`- und `const`-Werte derselben Property werden dagegen zu einem `enum`, etwa `mode`, wenn ihre Annotationen, etwa `description`, übereinstimmen, auch solche neben einem `$ref`. Eine Property, die nur manche Varianten definieren, behält deren Definitionen, auch wenn eine andere Variante sie nur annähme, weil sie zusätzliche Properties offen lässt; so passt jeder Aufruf, der dem zusammengeführten Schema folgt, weiter zu einer Variante.
- **`required`.** Die Properties, die jede Variante verlangt; `allOf`-Teile fügen ihre hinzu.
- **`additionalProperties`** und andere Schlüsselwörter bleiben, wenn jede Variante denselben Wert hat, etwa `additionalProperties: false`. `$defs`, `definitions`, `$schema`, `title` und `description` der Wurzel bleiben, wie sie sind, damit Verweise in Properties weiter aufgelöst werden.
- **Beschreibung.** Bei mehr als einer Variante endet die Beschreibung des Tools mit einer Liste der Varianten, damit das Modell weiter weiß, welche Felder zusammengehören: `1. mode "view": requires mode, id.` Ein Schlüsselwort, das nur manche Varianten haben und das das zusammengeführte Objekt daher nicht tragen kann, nennt die Zeile seiner Variante, etwa `; with minProperties 1`, und die eigene `description` eines Zweigs beschließt seine Zeile. Das zusammengeführte Objekt nimmt jede Kombination an; welche Argumente das Tool annimmt, entscheidet weiter das eigene Schema der App.
- **Unverändert.** Unions in Properties, eine Union an der Wurzel, die das Ziel annimmt, und die Argumente von Tool-Aufrufen.
- **Abgelehnt.** Eine Union an der Wurzel ohne Zweige, zu der keine Argumente passen, eine Union an der Wurzel mit einem Zweig, der kein Objekt ist, etwa `{"type": "string"}`, ein `$ref`, der nicht in die `$defs` oder `definitions` des Schemas zeigt, `$dynamicRef` und `$recursiveRef`, die sich nach ihrer Stelle auflösen, eine `$id` unterhalb der Wurzel, die die Basis relativer Verweise setzt, ein lokaler `$ref`, dessen Ziel das Zusammenführen verschieben oder ändern würde, etwa in die eigenen `$defs` eines Zweigs oder auf `#`, Teile, die sich nicht exakt kombinieren lassen, etwa zwei verschiedene `minProperties` oder `additionalProperties: false` gegen eine Property, die ein anderer Teil verlangt, oder gegen die `patternProperties` eines anderen Teils, `unevaluatedProperties` neben `patternProperties` oder einer Bedingung, andere Schlüsselwörter als Annotationen neben einem `$ref`, wenn `$schema` keinen Draft nennt, eine Wurzel, die mehr als 64 Varianten ergibt, und eine, deren Zusammenführung mehr als 4096 Schemas aufklappen würde, wobei jeder verfolgte `$ref` zählt (jede Definition wird einmal aufgeklappt und gemerkt), sind `Unsupported`. Die Meldung nennt das Tool, und `param` ist sein Pfad in der Anfrage.

Jedes zusammengeführte Tool nennt der Header `kaeso-adapted` der Antwort mit seinem Pfad in der Anfrage, etwa `tools[0].tools[3]` für das vierte Tool des ersten Namespace ([Antwort-Header](../../api/replies.md#antwort-header)), ebenso das Log des Gateways. Ein protokollierter Anfrage-Body behält das Schema der App. `ToolSchemaRoot` an `ChatProfile` und `ResponsesProfile` sagt, was ein Anbieter annimmt; Anthropic Messages bekommt immer ein einziges Objekt. Fixture: `openai_responses/requests/codex-desktop-root-union.json`.

## Tool-Suche

Anthropics Tool-Suche lädt Tools bei Bedarf. Ein Tool mit `defer_loading: true` bleibt aus dem Kontext des Modells, bis eine Suche einen `tool_reference`-Block mit seinem Namen liefert; ab dann sieht das Modell seine Definition in jedem Zug ([Tool-Suche](https://platform.claude.com/docs/en/agents-and-tools/tool-use/tool-search-tool)). Claude Code sucht mit seinem eigenen Tool `ToolSearch`: Jede Sitzung beginnt mit einem zurückgestellten `DeferredToolPlaceholder`, und sobald `ToolSearch` ein Tool findet, sendet jede spätere Anfrage dieses Tool zurückgestellt und ein `tool_result` mit seiner `tool_reference`. Andere Formate kennen keine zurückgestellten Tools, daher tut Kaeso für sie, was Anthropic tut:

- **Tools.** Ein Tool mit `defer_loading: true` wird weggelassen, bis eine `tool_reference` im Gespräch es nennt, und dann als gewöhnliches Funktions-Tool gesendet. Ein zurückgestelltes Tool, das `tool_choice` erzwingt, wird ebenfalls gesendet: Claude nimmt das vor einer Suche an, und andere Formate können nur ein Tool erzwingen, das sie bekommen haben. `defer_loading: false`, der Standard, wird weggelassen.
- **Referenzen.** Ein `tool_reference`-Block in einem `tool_result` wird zu einem Textblock mit dem Namen des Tools, sodass das Modell liest, welches Tool die Suche geladen hat.
- **Abgelehnt wie bei Anthropic**, mit `InvalidRequest` und Anthropics Meldung: eine Referenz auf ein Tool, das die Anfrage nicht sendet, und eine Anfrage, deren Tools alle zurückgestellt sind.
- **Abgelehnt** mit `Unsupported`: ein `defer_loading`, das kein Boolean ist, und eine `tool_reference` außerhalb eines `tool_result` oder mit einem Feld, das Kaeso nicht kennt.

Anthropic-Modelle bekommen zurückgestellte Tools und Referenzen wie gesendet. Die Beta `advanced-tool-use-2025-11-20`, die die Tool-Suche einschaltet, steht im Header `anthropic-beta`, den andere Formate nicht bekommen ([Allowlist](#allowlist)).

## Inline-Tools

Anthropics Inline-Tools ändern die Tool-Liste mitten im Gespräch: Eine Nachricht mit `role: "system"` trägt `tool_addition`- und `tool_removal`-Blöcke, die dem Modell ein Tool ab dieser Stelle anbieten oder es entziehen, während `tools` wie gesendet bleibt und der Prompt-Cache hält ([Tool-Änderungen mitten im Gespräch](https://platform.claude.com/docs/en/build-with-claude/mid-conversation-system-messages#mid-conversation-tool-changes)). Eine `tool_addition` nennt ein deklariertes Tool mit einer `tool_reference`, was auch ein zurückgestelltes Tool sichtbar macht, oder definiert mit einer `tool_definition` ein neues Tool. Claude Code sendet so die Tools eines MCP-Servers, der sich während einer Sitzung verbindet, und entzieht sie wieder, wenn der Server verschwindet. Andere Formate nehmen eine Tool-Liste pro Anfrage, daher sendet Kaeso ihnen die Tools, die am Ende des Gesprächs angeboten sind:

- **Definitionen** werden gewöhnliche Tools; eine mit dem Namen eines deklarierten Tools ersetzt es an seiner Stelle, ein neuer Name kommt ans Ende der Liste. Eine Definition mit `defer_loading: true` bleibt draußen, bis eine `tool_reference` sie anbietet ([Tool-Suche](#tool-suche)). Das `cache_control` des Blocks wird zum Cache-Hinweis des Tools.
- **Referenzen** bieten das genannte Tool an, ob zurückgestellt oder zuvor entzogen, und ein `tool_removal` entzieht es, auch wenn eine spätere Suche es laden würde. Die Blöcke verlassen die Systemnachricht; eine Nachricht ohne weiteren Inhalt wird weggelassen, eine mit Text behält den Text ([Systemnachrichten](#systemnachrichten)).
- **Genannt in `kaeso-adapted`** mit dem Pfad des Blocks, etwa `messages[4].blocks[1]`, damit die App sieht, dass das Modell eine von Kaeso gebaute Tool-Liste bekam ([Antwort-Header](../../api/replies.md#antwort-header)). Ein protokollierter Anfragekörper behält die Blöcke.
- **Abgelehnt wie bei Anthropic**, mit `InvalidRequest`: eine Referenz auf ein Tool, das weder `tools` noch eine frühere Definition nennt, und ein `tool_removal`, das eine Definition trägt.
- **Abgelehnt** mit `Unsupported`: ein Block oder eine Referenz mit einem Feld, das Kaeso nicht kennt, `mcp_tool_reference` und `mcp_toolset_reference` des MCP-Connectors, die in anderen Formaten keine Entsprechung haben, und die Definition eines Server-Tools, die wie dasselbe Tool in `tools` abgelehnt wird.

Anthropic-Modelle bekommen die Blöcke wie gesendet, zusammen mit der Beta `inline-tools-2026-09-15` in `anthropic-beta`. Fixture: `anthropic_messages/requests/claude-code-inline-tools.json`.

## Weggelassene Tools

Diese Tools werden aus einer Anfrage weggelassen statt abgelehnt (`cross::TOOLS_LEFT_OUT`). Jedes bietet dem Modell nur etwas an, das es nutzen kann, und eine App wie Codex fügt es jeder Anfrage hinzu, ohne Schalter pro Modell: Eine Ablehnung würde jedes Modell ohne das Tool aus dieser App unbrauchbar machen. Das Modell antwortet, wie es ohne das Tool antworten würde. Jedes weggelassene Tool wird im Header `kaeso-left-out` der Antwort ([Antwort-Header](../../api/replies.md#antwort-header)) und im Log des Gateways genannt, und ein protokollierter Anfrage-Body behält die Tools der App.

| Tool | Von | Nach | Wann |
| --- | --- | --- | --- |
| `web_search` | `openai_responses` | `openai_chat` | immer: Chat Completions hat keine gehostete Suche |
| `web_search` | `openai_responses` | `anthropic_messages` | `external_web_access: false`: Claude sucht immer live |
| `web_search` | `openai_responses` | `openai_responses` | `external_web_access: false`, für einen Anbieter, dessen Profil `WebSearchTool::Xai` hat: SpaceX sucht immer live |
| `web_search` | `openai_responses` | `openai_responses` | immer, für einen Anbieter, dessen Profil `without_hosted_tools()` hat, etwa Hetzner; ebenso die Versionen von Anthropics Suche |
| `web_search` | `openai_responses` | `anthropic_messages` | immer, für einen Anbieter, dessen Profil `without_server_tools()` hat, etwa Hetzner; ebenso die Versionen von Anthropics Suche |
| `web_search_20250305` | `anthropic_messages` | `openai_chat` | immer: Chat Completions hat keine gehostete Suche |
| `web_search_20260209` | `anthropic_messages` | `openai_chat` | immer: Chat Completions hat keine gehostete Suche |
| `web_search_20260318` | `anthropic_messages` | `openai_chat` | immer: Chat Completions hat keine gehostete Suche |
| `web_search` | `openai_responses` | `gemini` | immer: das Tool `googleSearch` von Gemini nimmt keine der Einstellungen der Suche und antwortet mit Grounding-Metadaten statt mit Suchaufrufen |
| `web_search_20250305` | `anthropic_messages` | `gemini` | immer: wie oben |
| `web_search_20260209` | `anthropic_messages` | `gemini` | immer: wie oben |
| `web_search_20260318` | `anthropic_messages` | `gemini` | immer: wie oben |

Eine `tool_choice`, die ein weggelassenes Tool verlangt, selbst oder in `allowed_tools`, ist `Unsupported`. Wird jedes Tool weggelassen, entfallen auch `tool_choice: "auto"` oder `"none"` und `parallel_tool_calls` und werden in `kaeso-left-out` genannt, weil Anbieter sie ohne Tools ablehnen. `tool_choice: "required"` oder ein benanntes Tool ist `Unsupported`, da kein Tool zum Aufrufen bliebe. Nur die Responses-API von OpenAI nimmt eine `tool_choice` in einer Anfrage an, die die App ohne Tools gesendet hat, etwa einen Hilfsaufruf von Codex; für jeden anderen Anbieter entfallen `auto` und `none` ebenso, und ein erzwungenes Tool ist ein `invalid_request`.

Claudes Suchen erreichen eine Responses-App als `web_search_call`-Items. Ein `server_tool_use`-Block namens `web_search` wird zu einem Item mit der ID `ws_kaeso_…` und `action: {type: search, query}`. Sein Status ist `completed`, sobald das passende `web_search_tool_result` eintrifft, `failed`, wenn dieses Ergebnis ein Fehler ist, und `in_progress`, wenn die Antwort vorher endet, wie bei `pause_turn`. Streams senden `response.output_item.added`, `response.web_search_call.in_progress`, `.searching`, `.completed` und `response.output_item.done`. Die Ergebnisse selbst und die Zitate der Antwort werden weggelassen, wie andere Daten, die das Format der App nicht zeigen kann.

`web_search_call`-Items, die eine App zurücksendet, werden für Anthropic und Chat Completions verworfen. Anthropic spielt eine Suche nur mit ihren verschlüsselten Ergebnissen erneut ab, die diese Items nicht tragen, und Chat Completions hat kein solches Item. Die Antwort, die sie nutzte, bleibt im Gespräch. Items mit Kaesos `ws_kaeso_`-IDs werden auch für jedes Responses-Ziel verworfen, weil kein Responses-Anbieter sie ausgegeben hat. Jedes verworfene Item wird in `kaeso-left-out` mit Typ und ID genannt, etwa `web_search_call ws_67c9…`.

Die Suchen eines Responses-Modells erreichen eine Anthropic-App wie die von Claude. Jedes `web_search_call`-Item, das gesucht hat und abgeschlossen oder fehlgeschlagen ist, wird zu einem `server_tool_use`-Block namens `web_search` mit der ID `srvtoolu_kaeso_…` und `input: {query}`, gefolgt von einem `web_search_tool_result`. Eine abgeschlossene Suche listet ihre Quellen als `web_search_result`-Einträge: `title` wiederholt die `url` und `encrypted_content` ist leer, weil Responses nur die Adresse meldet, und `page_age` ist `null`. Eine fehlgeschlagene Suche wird zum Fehler `unavailable`.

Streams senden eine Suche, sobald ihr Item fertig ist: den Start von `server_tool_use`, ein `input_json_delta` mit der Anfrage und das Ergebnis. Items, die beim Ende der Antwort noch laufen, Items, die eine Seite öffnen oder in ihr suchen (`open_page`, `find_in_page`), und die `url_citation`-Anmerkungen der Antwort werden weggelassen, wie andere Daten, die das Format der App nicht zeigen kann. `usage.server_tool_use.web_search_requests` zählt die abgeschlossenen Suchen, weil eine fehlgeschlagene Suche nicht berechnet wird.

`server_tool_use`-Blöcke namens `web_search` und ihre `web_search_tool_result`-Blöcke werden verworfen, wenn eine App sie an ein anderes Format sendet, zusammen mit den `web_search_result_location`-Zitaten, die auf sie verweisen, so wie `web_search_call`-Items für Anthropic. Die Antwort, die sie nutzte, bleibt. Claude bekommt seine eigenen Blöcke unverändert zurück; Blöcke mit Kaesos `srvtoolu_kaeso_`-IDs werden auch für Claude verworfen, weil Claude ein Ergebnis ohne seinen verschlüsselten Inhalt nicht erneut abspielen kann. Jeder verworfene Block wird in `kaeso-left-out` mit Typ und ID genannt, etwa `server_tool_use srvtoolu_01…`, und verworfene Zitate mit ihrem Block, etwa `messages[1].blocks[2].citations`.

## Tool-Verlauf von Codex

Ein Codex-Thread, der auf einem GPT-Modell begann oder ein Freiform-Tool aufrief, enthält Items, die nur OpenAI Responses kennt. Läuft der Thread in einem anderen Format weiter, werden sie zu gewöhnlichen Tool-Aufrufen und -Ergebnissen, sodass das Modell den Verlauf behält; andere Responses-Anbieter bekommen einige davon ebenso, wie unter der Tabelle beschrieben:

| Responses-Item | KPP |
| --- | --- |
| `custom_tool_call` (ein Freiform-Tool wie `apply_patch` von Codex) | `Block::ToolCall` mit dem Namen des Tools (`<namespace>__<name>` bei einem `namespace`), sein `input`-Text als Argument `input` |
| `custom_tool_call_output` | `Block::ToolResult`, gelesen wie ein `function_call_output` |
| `local_shell_call` | `Block::ToolCall` namens `local_shell`, sein `action`-Objekt als Argumente |
| `local_shell_call_output` | `Block::ToolResult` für den Aufruf, den seine `id` nennt; Codex sendet stattdessen ein `function_call_output` |

Ein umgewandelter Aufruf wird Teil der Assistentenrunde daneben und ein umgewandeltes Ergebnis Teil der Benutzerrunde daneben, wie bei `function_call`- und `function_call_output`-Items. Parallele Aufrufe bleiben eine Runde, und ihre Ergebnisse folgen direkt darauf, wie Chat Completions es verlangt.

OpenAI bekommt die Items wie gesendet. Responses-Anbieter ohne Freiform-Tools, etwa SpaceX, bekommen `custom_tool_call` und `custom_tool_call_output` an derselben Stelle als `function_call`- und `function_call_output`-Items, die das Funktions-Tool aufrufen, zu dem das Freiform-Tool wurde; `id` und `status` der Items beschreiben die Custom-Items und fallen weg. SpaceX lehnt einen `custom_tool_call` ohne `id` mit einem 422 ab, und Kaeso sendet seine eigenen `ctc_kaeso_…`-IDs nie (`openai_responses/providers/xai/requests/codex-freeform-after-apply-patch.json`). `local_shell_call` und `local_shell_call_output` bekommt SpaceX wie oben als Tool-Aufrufe und Ergebnisse, weil es stattdessen `shell_call`-Items annimmt. Die Reasoning-Items von GPT fallen für SpaceX weg, weil SpaceX OpenAIs `encrypted_content` nicht entschlüsseln kann und die Anfrage ablehnen würde ([SpaceX](openai-responses-providers.md#spacex)). Ein Item, das nicht die Form oben hat, bleibt ein unbekannter Block und wird wie einer abgelehnt.

## Agentennachrichten von Codex

Wenn Codex Subagenten startet, schreiben sich die Agenten mit `agent_message`-Input-Items: die Aufgabe des Root-Agenten an einen Subagenten (`NEW_TASK`) und die Antworten jedes Agenten, mit einem Pfad als `author` und `recipient`, etwa `/root/request_path`. Nur OpenAI liest sie. Jeder andere Anbieter erhält sie in jedem Format als Nachrichten:

- **Rolle.** Codex behält die Nachrichten, die ein Agent empfangen hat, und bei einem abgezweigten Subagenten auch die, die sein übergeordneter Agent vor der Abzweigung empfangen hat; jede wird deshalb eine `user`-Nachricht. Ältere Versionen, etwa 0.165, behielten auch, was der Root-Agent an einen Subagenten schrieb: Eine Nachricht, an deren Autor eine spätere Agentennachricht gerichtet ist, wird eine `assistant`-Nachricht.
- **Text.** Die `input_text`- und `output_text`-Teile der Nachricht und ihre `encrypted_content`-Teile, in die Codex den Klartext der Aufgabe schreibt. Der eigene Kopf von Codex (`Message Type: …`, `Sender: …`) bleibt am Anfang; ohne ihn beginnt der Text mit `Message from <author> to <recipient>:`.
- **Weggelassen.** Die `id` des Items, die nur OpenAI auflösen kann. Jede Nachricht wird im Header `kaeso-adapted` der Antwort genannt, etwa `agent message amsg_…`.

Ein `encrypted_content`, das Chiffretext ist (eine ununterbrochene Base64-Folge), kann nur OpenAI lesen; überall sonst ist es `Unsupported`, ebenso ein Teil anderen Typs. OpenAI verschlüsselt, was ein GPT-Modell in die Parameter schreibt, die Codex mit `encrypted: true` kennzeichnet: die `message` von `spawn_agent`, `send_message` und `followup_task`.

Ein API-Schlüssel von OpenAI bekommt die Items wie gesendet. Die Route eines ChatGPT-Abos lehnt sie ab. Ist der Anbieter-Schlüssel ein ChatGPT-Konto, wird deshalb jedes an derselben Stelle zu Items, die diese Route annimmt:

- **Lesbarer Text** wird eine Nachricht, wie oben.
- **Chiffretext** bleibt verschlüsselt. OpenAI liest ihn auch in den Argumenten eines Aufrufs eines der `collaboration`-Tools von Codex. Er geht deshalb als `message` eines `send_message`-Aufrufs, dessen `call_id` aus der `id` des Items entsteht, gefolgt von der Ausgabe des Aufrufs, `Delivered.`, und einer `user`-Nachricht mit dem Kopf von Codex, die auf den Aufruf verweist. Eine Nachricht, die der Agent selbst geschrieben hat, besteht nur aus Aufruf und Ausgabe.
- **Dieselben Bytes in jedem Zug.** Nichts in den umgewandelten Items hängt von der Zeit oder der Anfrage ab, sodass der Anfang des Gesprächs im Prompt-Cache bleibt.

Fixtures: `openai_responses/providers/xai/requests/codex-multi-agent.json` (die erste Anfrage eines Subagenten) und `codex-multi-agent-root.json` (ein späterer Zug des Root-Agenten), mit Chiffretext `openai_responses/requests/codex-subagent-encrypted-task.json` und `codex-root-agent-messages.json`.

## Text von außen in Codex

Codex schreibt Text, dem es nicht vertraut, etwa das Ziel eines Threads (`goal_objective`), einen genehmigten Plan, eine Nachricht aus einem anderen Thread oder die Ausgabe eines Hooks, als `function_call_output`, das keinen Aufruf beantwortet: mit `name` und `namespace`, aber ohne `call_id`. Die Responses-API von OpenAI nimmt das Item an und erhält es wie gesendet. SpaceX lehnt es mit einem 422 ab, das API-Dokument von Azure verlangt `call_id`, und kein anderes Format kennt ein solches Ergebnis. Jeder andere Anbieter erhält es deshalb als `user`-Nachricht:

- **Text.** `<external_goal_objective>…</external_goal_objective>`, so wie Codex selbst es für Modelle ohne diese Items schreibt; der Text bleibt damit als Text von außen gekennzeichnet. Ohne brauchbaren Namen heißt das Tag `external_untrusted_content`. Eine Ausgabe in Teilen behält sie zwischen den Tags, auch Bilder.
- **Stelle.** Dort, wo das Item stand. Zwischen einem Aufruf und seinem Ergebnis rückt es hinter das letzte offene Ergebnis, weil Anbieter Ergebnisse direkt nach ihren Aufrufen erwarten. Eine Nachricht, die der Agent erhalten hat, rückt genauso; eine selbst geschriebene steht vor den Aufrufen, damit die Unterhaltung weiter mit deren Ergebnissen endet.
- **Weggelassen.** `id`, `namespace` und andere Felder, die das Item beschreiben. Jedes Item steht in `kaeso-adapted`, etwa `tool output fco_…`.

Eine Ausgabe mit `encrypted_content`, etwa die eines Memory-Hooks, kann nur OpenAI lesen; überall sonst ist sie `Unsupported`. Fixtures: `codex-goal.json`, `codex-goal-between-results.json`, `codex-tool-output-parts.json` und `codex-hook-encrypted.json` in `openai_responses/requests`.

## Strikte Tools

Ein Funktions-Tool aus Chat Completions, Anthropic oder Gemini ist nicht strikt, außer es sagt es, während Responses für ein Tool ohne `strict` den Strict-Modus versucht, der jedes Argument zur Pflicht macht ([Function Calling](https://developers.openai.com/api/docs/guides/function-calling#strict-mode)). Der Responses-Encoder sendet ein Tool aus einem anderen Dialekt ohne `strict` daher mit `strict: false`, sodass das Modell optionale Argumente weglassen kann.

## Argumente von Tool-Aufrufen

Die Argumente eines Tool-Aufrufs sind in jedem Format ein JSON-Objekt. Chat Completions und Responses übertragen sie als String, sodass ein Aufruf mit Text ankommen kann, der keines ist. Kaeso behandelt solchen Text auf jedem Weg gleich:

- **Leere Argumente.** Ein Aufruf eines Tools ohne Parameter, etwa `get_goal` von Codex, hat `{}` als Argumente. Claude streamt einen solchen Aufruf ohne Argumenttext, daher bekommen Chat-Completions- und Responses-Apps dafür `"{}"`, wenn der Block endet, denn `arguments` enthält die Argumente des Aufrufs als JSON (`ChatCompletionMessageToolCall`, `FunctionToolCall`). Leere `arguments`, die eine App zurückschickt, werden als `{}` gelesen; ein Anbieter im eigenen Format der App bekommt sie so zurück, wie sie gesendet wurden. Fixtures: `anthropic_messages/streams/tools-no-input.sse`, `openai_responses/requests/codex-desktop-blank-arguments.json`.
- **Andere Werte im Gespräch, für Anthropic.** `tool_use.input` muss ein Objekt sein, und Anthropic lehnt die ganze Anfrage ab, wenn eines im Verlauf keines ist. Ein Aufruf aus einem anderen Format, dessen Argumente etwas anderes sind, wird deshalb zu einem Objekt: Text, der kein JSON ist, etwa von einem Ausgabelimit abgeschnittene Argumente, wird zu `{"input": "<der Text>"}`, wie die [Eingabe eines Freiform-Tools](#tool-verlauf-von-codex); ein Array, eine Zahl oder ein Wahrheitswert wird zu `{"input": <der Wert>}`; und `null` wird zu `{}`. Das Modell sieht, was es geschrieben hat, und das Tool-Ergebnis danach. Jeder solche Aufruf wird in `kaeso-adapted` als `tool call` mit seiner ID genannt, etwa `tool call call_abc`. Anbieter von Chat Completions und Responses bekommen die Argumente wie gesendet. Ein eigenes `tool_use` einer Anthropic-App mit einem `input`, das kein Objekt ist, bleibt `Unsupported`.
- **Antworten.** Eine Antwort an eine Anthropic-App mit einem Tool-Aufruf, dessen Argumente kein Objekt sind, wird abgelehnt, weil die App das Tool mit Argumenten ausführen würde, die das Modell nie geschrieben hat ([Antworten bei Anthropic](anthropic-messages.md#antworten)).

## Leerer Inhalt

Eine Nachricht kann nichts sagen: `null` oder `""` als Inhalt, ein leerer Textteil oder `content: []` aus Chat Completions. Das Schema von OpenAI verlangt mindestens einen Teil (`minItems: 1`), und OpenAI lehnt `[]` ab. Grok Build (früher Cursor) schickt eine Runde, die nur Tool-Aufrufe enthält, trotzdem mit `content: []` zurück.

- **`[]` aus Chat Completions.** Auf einer Assistentennachricht ist es kein Inhalt, wie `null`. Auf jeder anderen Nachricht ist es ein leerer Textblock, wie `""`. Chat-Anbieter bekommen stattdessen `null` oder `""`, da OpenAI `[]` ablehnt. Ein Anbieter mit `with_empty_content_arrays()` im Profil bekommt `[]` zurück.
- **Eine Nachricht ohne alles.** Eine Assistentennachricht ohne Inhalt, Tool-Aufrufe, veraltetes `function_call`, Verweigerung, Audio oder zurückgeschicktes Reasoning wird abgelehnt wie bei `null` ("Message N has no content.").
- **Leerer Text.** Anthropic, Bedrock und Gemini bekommen keinen dort, wo sie ihn ablehnen, und keine Nachricht, die dadurch leer bleibt ([Anthropic](anthropic-messages.md#anfragen-aus-anderen-dialekten), [Bedrock](bedrock-converse.md#anfrage), [Gemini](gemini.md#anfragen-aus-anderen-dialekten)).

## Nutzung

`Usage::input_tokens` schließt Cache-Lesevorgänge und Cache-Schreibvorgänge aus, die eigene Felder sind. Das entspricht den Preisen im KPMR-Katalog, sodass sich die Kosten als Summe aus jeder Anzahl mal ihrem Preis ergeben. Das rohe Nutzungsobjekt des Anbieters bleibt immer erhalten.

## Kosten in der Nutzung

`kaeso_codecs::Cost` ist, was ein Gateway berechnet hat: der Betrag in US-Dollar als Dezimalzeichenkette (`Amount`), ob ein Teil keinen Preis hatte (`partial`), und der Betrag in einer anderen Währung (`LocalCost`). Es gehört nicht zu KPPs `Usage`, weil keine Antwort eines Anbieters es nennt: Ein Decoder füllt es nie, und ein `cost`, das ein Anbieter wie OpenRouter schreibt, bleibt in `usage.raw`.

Ein Encoder erhält die Kosten aus `EncodeCtx::pricer`, einem `Pricer`, den er mit der Nutzung aufruft, mit der die Antwort endet. Mit einem Pricer entfernt jeder Encoder die Kostenfelder, die ein Anbieter geschrieben hat, aus jedem Nutzungsobjekt. Die Kosten des Pricers schreibt er nur in das letzte: in die Nutzung der Antwort oder die, mit der ein Stream endet. Das gilt auch für den Stream eines Anbieters im selben Dialekt, den er weiterreicht. Laufende Nutzung, etwa die von Chat Completions vor dem `finish_reason` oder die früherer Gemini-Chunks, erhält keine Kosten. Ohne Pricer wird die Nutzung so geschrieben, wie sie kam. Der Betrag geht nur mit höchstens 15 signifikanten Stellen als JSON-Zahl hinaus, die ein Double genau hält; ein längerer bleibt weg.

| Wire | KPP |
|---|---|
| `cost` | `Cost::usd`, als JSON-Zahl, nach OpenRouters [Usage Accounting](https://openrouter.ai/docs/cookbook/administration/usage-accounting) |
| `cost_partial` (Gemini: `costPartial`) | `Cost::partial`; nur geschrieben, wenn `true` |
| `cost_currency`, `cost_in_currency` (Gemini: `costCurrency`, `costInCurrency`) | `Cost::local`; nur geschrieben, wenn gesetzt |

## Systemnachrichten

Eine Systemnachricht nach dem Beginn einer Unterhaltung bleibt als `Role::System`-Nachricht erhalten.

- **An Anthropic, aus Anthropic Messages:** unverändert gesendet; die API beurteilt ihre Position und welche Modelle sie unterstützen. Claude Code sendet solche Nachrichten bei jeder Anfrage.
- **An Anthropic, aus anderen Dialekten:** Der Text wird Teil der nächsten Benutzerrunde, nach ihren Tool-Ergebnissen, oder der letzten Benutzerrunde, wenn keine folgt. Codex sendet solche Nachrichten, wenn ein Thread das Modell (`<model_switch>`) oder den Modus (`<collaboration_mode>`) wechselt. Anthropic nimmt eine Systemnachricht nur direkt nach einer Benutzerrunde und direkt vor einer Assistentenrunde an, und nicht bei jedem Modell ([Systemnachrichten mitten in der Unterhaltung](https://platform.claude.com/docs/en/build-with-claude/mid-conversation-system-messages)). OpenAI-Apps setzen sie dagegen an beliebige Stellen, meist vor die Runde, die sie einleiten. Die Felder der Nachricht durchlaufen dieselbe Prüfung wie die jeder anderen Nachricht. Führende, vor jeder Benutzer- oder Assistentennachricht, werden Teil des System-Prompts; die meisten machen schon die Decoder dazu. Vor einer letzten Assistentennachricht, die Anthropic als Prefill fortsetzt, wird der Text stattdessen Teil der letzten Benutzerrunde.
- **An Gemini, aus jedem anderen Dialekt:** wie an Anthropic aus anderen Dialekten, weil Gemini Systemtext nur in `systemInstruction` annimmt. Auch die eigenen Systemnachrichten von Anthropic Messages werden Teil der nächsten Nutzer-Runde.
- **An OpenAI:** spätere `system`- oder `developer`-Nachrichten. Bei Chat Completions rückt eine solche Nachricht zwischen den Tool-Aufrufen einer Assistentennachricht und ihren Ergebnissen, auch eine zwischen zwei der Ergebnisse, hinter das letzte Ergebnis, weil Mistral dort eine Systemnachricht ablehnt (`Unexpected role 'tool' after role 'system'`). Ein Chat-Completions-Anbieter, dessen Profil `leading_system_only()` setzt, etwa Cerebras, erhält ihren Text stattdessen in der nächsten Benutzerrunde, wie Anthropic, weil Qwens Chat-Template dort eine Systemnachricht nach der ersten Runde ablehnt ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)).

## Keepalives

Ein Anbieter kann minutenlang streamen, ohne etwas zu erzeugen, das das Format der App zeigen kann: Claudes Thinking für eine App von OpenAI Chat, `ping`-Events von Anthropic, unbekannte Blöcke eines anderen Dialekts oder ein Reasoning-Modell von OpenAI, das während des Reasonings nichts sendet. Proxys mit Leerlauf-Timeouts (nginx und AWS ALB nach 60 Sekunden, Cloudflare nach 100) würden die Verbindung trennen, und die Zeit bis zum ersten Byte entspräche der gesamten Denkzeit. Daher verstummt ein laufender Stream nie wegen der Übersetzung: Jeder Stream-Encoder hat einen Keepalive-Frame, der in seinem Dialekt gültig ist und von den offiziellen SDKs ignoriert wird.

| Dialekt | Keepalive-Frame | Warum die SDKs ihn ignorieren |
| --- | --- | --- |
| OpenAI Chat Completions und Responses | Die SSE-Kommentarzeile `: keepalive` ohne Leerzeile: Die Leerzeile des nächsten Events beendet sie | Zeilen, die mit einem Doppelpunkt beginnen, sind in der SSE-Spezifikation Kommentare, und SSE-Parser überspringen sie. Eine Leerzeile danach ergäbe ein leeres Event, an dem ältere openai-go-Reader wie v1.8.2 in mods scheitern |
| Anthropic Messages | `event: ping` mit `data: {"type": "ping"}`, genau wie Anthropic es sendet | Die Anthropic-SDKs überspringen Ping-Events |
| Gemini API | Zwei Zeilenumbrüche (`\n\n`) | Das Python-, Go- (`google.golang.org/genai`) und JS-SDK (`@google/genai`) überspringen leere, durch `\n\n` getrennte Chunks, während ein Kommentar Python und ein einzelner Umbruch Go bricht |

Frames gelangen auf zwei Wegen auf die Leitung:

- **Im Stream.** Ein Encoder hängt den Frame an das an, was `StreamEncoder::encode` zurückgibt, wenn ein Event aus einem anderen Dialekt keine Bytes erzeugt hat. Ein Taktgeber begrenzt das ohne Uhr. Verborgener Text, etwa Thinking, das die App nicht sehen kann, oder gepufferte Tool-Argumente, löst einen Frame aus, sobald sich 1.024 Bytes angesammelt haben (`kaeso_codecs::HIDDEN_TEXT_PER_KEEPALIVE`). Ein größeres Event löst einen Frame aus. Ein Extra-Event eines anderen Dialekts, etwa Anthropics `ping`, zählt mit seiner Größe genauso. Ein eigenes Keepalive des Anbieters hat nur ein paar Dutzend Bytes und löst allein keinen Frame aus; die Stille darum deckt das Intervall des Gateways ab. Alles, was der Encoder schreibt, setzt die Zählung zurück. Events aus dem eigenen Dialekt der App lösen nie Frames aus, sodass eine Wiedergabe im selben Dialekt exakt bleibt.
- **Vom Gateway gesteuert.** `StreamEncoder::keepalive` liefert den Frame auf Abruf, für Stille beim Anbieter, die der Encoder nicht sehen kann. Das Gateway schreibt ihn, wenn es `KAESO_STREAMS_KEEPALIVE_INTERVAL` lang nichts an die App geschrieben hat, standardmäßig 15 Sekunden.

Das Anfrageprotokoll zählt beide Arten in `stream_progress.keepalives`. Ein eigenes Keepalive des Anbieters, das eine App desselben Dialekts wiedergegeben bekommt, etwa Anthropics `ping`, ist ein Event des Anbieters und wird nicht mitgezählt.

Der Encoder für OpenAI Chat sendet seinen Rollen-Chunk außerdem, sobald die Antwort beginnt, statt mit dem ersten Text. So hört die App vom Stream, während das Modell denkt.

## Strukturierte Ausgabe

Strukturierte Ausgabe an Anthropic nutzt die nativen Structured Outputs von Anthropic, nie eine Nachbildung über ein erzwungenes Tool.

- Anthropic hat keinen JSON-Modus, und seine Structured Outputs können kein offenes Objekt ausdrücken, weil jedes Objekt `additionalProperties: false` braucht. Das Ausgabeformat `json_object` geht deshalb als ein Satz am Ende des System-Prompts mit: "Answer with one JSON object and nothing else: no code fence, no text before or after it." `kaeso-adapted` nennt das Feld der App. Wie der JSON-Modus von OpenAI verspricht er kein Schema; anders als dort wird das Modell nicht Token für Token auf JSON festgelegt.
- Das Ausgabeformat von Anthropic ist nur ein Schema: Der `name` eines Schemas wird weggelassen, seine `description` steht vor der eigenen des Schemas, und `strict: false` wird strikt bedient. Ein Schema aus einem anderen Format wird in die Teilmenge umgeschrieben, die Claude annimmt, wie es die SDKs von Anthropic tun ([Anfragen aus anderen Dialekten](anthropic-messages.md#anfragen-aus-anderen-dialekten)).
- Schemas, die von Anthropic an OpenAI gehen, bekommen den Namen `response`, weil OpenAI einen verlangt.
- Gemini bekommt ein Schema als `responseJsonSchema` und `json_object` als `responseMimeType: "application/json"` allein; wie bei Anthropic entfällt der `name` eines Schemas, seine `description` steht vor der eigenen des Schemas, und `strict: false` wird strikt bedient.
- Amazon Bedrock Converse bekommt `json_object` ebenso, als Satz im System-Prompt; Schemas sind `Unsupported`.
- Ein Modell, das laut Katalogeintrag keine strukturierte Ausgabe hat (`false`), etwa `deepseek-flash`, kann kein Schema erzwingen. Hat sein Anbieter einen JSON-Modus ([`json_mode()`](openai-chat-providers.md#anbieterprofile)), sendet das Gateway `response_format: {"type": "json_object"}` und einen Satz am Ende des System-Prompts: „Answer with one JSON object that matches this JSON schema, and nothing else: …“, gefolgt von der `description` des Schemas. `kaeso-adapted` nennt das Feld der App. Die Antwort ist JSON, das Schema wird angewiesen, nicht erzwungen, und Kaeso prüft die Antwort nicht dagegen. Die Wurzel des Schemas muss ein Objekt sein, auch über einen lokalen `$ref` oder in jedem Zweig eines `anyOf` oder `oneOf`. Um den Typ der Wurzel zu finden, folgt Kaeso höchstens 256 Referenzen und Zweigen, einer geteilten Definition bei jedem Erreichen; darüber hinaus wird das Schema abgelehnt. Anderswo wird ein solches Schema abgelehnt. Ein Modell, über das der Eintrag nichts sagt (`null`), erhält das Schema wie gesendet.

## Zustandsbehaftete Responses-Funktionen

`conversation` und `background: true` brauchen Zustand bei OpenAI, und der Codec lehnt sie mit `Unsupported` ab.

`store` und `previous_response_id` werden als Extras-Felder des Responses-Dialekts dekodiert. Der Encoder für OpenAI Responses schreibt sie zurück; jeder andere Dialekt lehnt sie mit Namen ab, wie jedes fremde Extras-Feld ([Extras](#extras)). Ob eine Anfrage eine Antwort aufbewahren oder fortsetzen darf, entscheidet das Gateway vor dem Kodieren: `ResponsesProfile::stores_responses` des Ziels, ein API-Schlüssel, die Einstellungen des Projekts und wer die Antwort gespeichert hat (`services::stored_responses`). `openai_responses::stored_state` liest beide Felder.

## IDs von Antworten

Eine Antwort behält die ID des Anbieters unverändert, in welchem Format die App auch spricht. Eine Claude-Antwort erreicht eine OpenAI-Chat-Completions- oder Responses-App mit ihrer Anthropic-ID (`msg_…`). Eine OpenAI-Antwort erreicht eine Anthropic-Messages-App mit der ID von OpenAI (`chatcmpl-…` oder `resp_…`). Streams tragen dieselbe ID.

Die Codecs erfinden nie eine ID im Muster der App. Die ID des Anbieters benennt die Antwort beim Anbieter, und Apps behandeln IDs von Antworten als opake Zeichenketten. Eine Ausnahme sind Ausgabe-Items von Responses, weil andere Formate sie nicht haben ([Speicherung und IDs bei Responses](#speicherung-und-ids-bei-responses)). Ebenso ein Responses-Stream ohne Start-Event, der die ID `resp_kaeso_<created_at>` erhält ([OpenAI Responses](openai-responses.md)).

## Speicherung und IDs bei Responses

- **`store: false`.** Anfragen aus anderen Dialekten, die für OpenAI Responses kodiert werden, tragen `"store": false`: Kaeso ist zustandslos, und ohne dieses Feld würde OpenAI jede übersetzte Unterhaltung speichern. Aus Responses dekodierte Anfragen behalten die Schreibweise der App, daher bedeutet ein fehlendes `store` weiterhin, dass OpenAI die Antwort speichert.
- **Item-IDs.** Ausgabe-Items von Responses brauchen IDs, die Antworten aus anderen Dialekten nicht haben. Kaeso gibt ihnen IDs, die mit `msg_kaeso_`, `fc_kaeso_` und `rs_kaeso_` beginnen. Sendet eine App sie zurück, entfernt der Anfrage-Decoder sie, sodass OpenAI nie eine ID erhält, die es nicht selbst vergeben hat.

## Cache-Hinweise

Cache-Hinweise sind Hinweise, aber ein Ziel, das nur auf Anfrage cacht, wird trotzdem gefragt.

- **OpenAI und die anderen Anbieter von Chat Completions und Responses** cachen selbst, daher werden Hinweise aus anderen Dialekten für sie weggelassen. OpenAIs eigenes `prompt_cache_breakpoint` wird zu einem KPP-`CacheHint` dekodiert und nur in den Dialekt zurückgeschrieben, aus dem es kam. `prompt_cache_key` begleitet eine Anfrage zwischen Chat Completions und Responses, sodass der Anbieter eine Sitzung weiter zum selben Cache schickt.
- **Anthropic** cacht nur bis zu einem `cache_control`-Breakpoint ([Prompt-Caching](https://platform.claude.com/docs/en/build-with-claude/prompt-caching)). Eine Generierungsanfrage aus einem anderen Dialekt ohne Cache-Hinweis bekommt drei:
  - einen am letzten Funktions-Tool, sodass die Tool-Liste auch dann aus dem Cache gelesen wird, wenn sich der System-Prompt ändert;
  - einen am letzten System-Block, sodass Tools und System-Prompt auch dann aus dem Cache gelesen werden, wenn ein Zug mehr als die 20 Blöcke hinzufügt, die Anthropic von einem Breakpoint aus zurückschaut;
  - einen am letzten Inhaltsblock der Unterhaltung, der von Zug zu Zug nach vorn wandert.

  Alle drei sitzen an Blöcken statt automatisches Caching auf oberster Ebene zu nutzen, sodass auch Anthropic-kompatible Anbieter sie annehmen, die nur Block-Breakpoints kennen, wie Claude Code sie sendet.
- **Amazon Bedrock Converse** cacht nur bis zu einem `cachePoint`-Block. Jeder Hinweis wird zu einem solchen nach seinem Block oder Tool, mit seiner Lebensdauer; eine Anfrage ohne Hinweise bekommt keinen.
- **Die eigenen Hinweise der App gehen vor.** Eine Anfrage mit Cache-Hinweisen behält nur diese. Anthropic nimmt höchstens 4 Breakpoints an; schickt eine App mehr, werden die frühesten weggelassen. OpenAIs `prompt_cache_options` mit `mode: explicit` und ohne Breakpoint cacht nichts, wie bei OpenAI. Token-Zählungen bekommen keine Breakpoints.
- **Lebensdauer.** Anthropic hält einen Cache 5 Minuten oder 1 Stunde. Bittet die App OpenAI, ihn länger als 5 Minuten zu halten, mit `prompt_cache_retention: "24h"` oder einer `prompt_cache_options.ttl` wie `30m`, fragt jeder an Anthropic gesendete Breakpoint nach `1h`.
- **Jeder Zug wiederholt den vorigen.** Zug *n+1* einer Unterhaltung wird zu denselben Tools, demselben System-Prompt, derselben Denk-Einstellung und denselben Nachrichten kodiert wie Zug *n*, gefolgt von den neuen Nachrichten; nur der Breakpoint der Unterhaltung wandert, und Anthropic zählt Breakpoints nicht zum Präfix, sodass jeder Zug liest, was der vorige geschrieben hat (`crates/kaeso-codecs/tests/prompt_cache.rs`).

## Tool-Fehler

`ToolResult.is_error` ist ein Hinweis für Ziele ohne Fehler-Flag, also OpenAI Chat und Responses: Es wird weggelassen, und der Inhalt des Ergebnisses trägt den Fehlertext. Würde es abgelehnt, ließe sich kein fehlgeschlagener Tool-Aufruf eines Clients im Anthropic-Format wie Claude Code mehr an OpenAI routen.

## Dateien

Eine Datei-ID eines Anbieters (`file-…`) ist nur im Dateispeicher dieses Anbieters nutzbar. Die beiden OpenAI-Dialekte für Generierung teilen sich einen solchen Speicher, ebenso die beiden Gemini-Dialekte, daher nimmt `cross::check_foreign` den `Origin` des Ziels entgegen, also seinen Dialekt und Anbieter. Datei-IDs, die zu einem anderen Anbieter wechseln, sind `Unsupported`.
