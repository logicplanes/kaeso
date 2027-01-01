---
title: Codex-Gespräche über Formate hinweg
nav: Codex
description: Was andere Anbieter von den Items eines Codex-Gesprächs bekommen, die nur OpenAIs Responses-API liest.
order: 3
---

Ein Codex-Gespräch enthält Items, die nur OpenAIs Responses-API liest. OpenAI bekommt sie so, wie sie gesendet wurden. Diese Seite beschreibt, was jeder andere Anbieter in jedem Format an ihrer Stelle bekommt, damit ein Thread von einem GPT-Modell zu jedem anderen Modell und zurück wechseln kann.

## Tool-Verlauf

Ein Codex-Thread, der auf einem GPT-Modell begann oder ein Freiform-Tool aufrief, enthält Items, die nur OpenAI Responses kennt. Läuft der Thread in einem anderen Format weiter, werden sie zu gewöhnlichen Tool-Aufrufen und -Ergebnissen, sodass das Modell den Verlauf behält; andere Responses-Anbieter bekommen einige davon ebenso, wie unter der Tabelle beschrieben:

| Responses-Item | KPP |
| --- | --- |
| `custom_tool_call` (ein Freiform-Tool wie `apply_patch` von Codex) | `Block::ToolCall` mit dem Namen des Tools (`<namespace>__<name>` bei einem `namespace`), sein `input`-Text als Argument `input` |
| `custom_tool_call_output` | `Block::ToolResult`, gelesen wie ein `function_call_output` |
| `local_shell_call` | `Block::ToolCall` namens `local_shell`, sein `action`-Objekt als Argumente; ohne `call_id` gilt seine `id` |
| `local_shell_call_output` | `Block::ToolResult` für den Aufruf, den seine `id` nennt; Codex sendet stattdessen ein `function_call_output` |

Ein umgewandelter Aufruf wird Teil der Assistentenrunde daneben und ein umgewandeltes Ergebnis Teil der Benutzerrunde daneben, wie bei `function_call`- und `function_call_output`-Items. Parallele Aufrufe bleiben eine Runde, und ihre Ergebnisse folgen direkt darauf, wie Chat Completions es verlangt.

OpenAI bekommt die Items wie gesendet. Responses-Anbieter ohne Freiform-Tools, etwa SpaceX, bekommen `custom_tool_call` und `custom_tool_call_output` an derselben Stelle als `function_call`- und `function_call_output`-Items, die das Funktions-Tool aufrufen, zu dem das Freiform-Tool wurde; `id` und `status` der Items beschreiben die Custom-Items und fallen weg. SpaceX lehnt einen `custom_tool_call` ohne `id` mit einem 422 ab, und Kaeso sendet seine eigenen `ctc_kaeso_…`-IDs nie (`openai_responses/providers/xai/requests/codex-freeform-after-apply-patch.json`). `local_shell_call` und `local_shell_call_output` bekommt SpaceX wie oben als Tool-Aufrufe und Ergebnisse, weil es stattdessen `shell_call`-Items annimmt. Die Reasoning-Items von GPT fallen für SpaceX weg, weil SpaceX OpenAIs `encrypted_content` nicht entschlüsseln kann und die Anfrage ablehnen würde ([SpaceX](openai-responses-providers.md#spacex)). Ein Item, das nicht die Form oben hat, bleibt ein unbekannter Block und wird wie einer abgelehnt.

## Tools im Gesprächsverlauf

Für Modelle, deren Eintrag im Katalog von Codex `use_responses_lite` setzt, etwa die GPT-6-Modelle, sendet Codex kein `tools`. Seine Tools stehen in einem `additional_tools`-Input-Item am Anfang des Gesprächs, nach Namespaces gruppiert, und die ohne eigenen Namespace im Namespace `functions`. Ein späteres Item enthält nur die Tools, die sich geändert haben. Nur OpenAI liest diese Items und erhält sie wie gesendet. Für jeden anderen Anbieter nimmt Kaeso sie in jedem Format aus dem Gespräch heraus:

- **Ohne `tools`.** Die Tools der Items werden zu den Tools der Anfrage und werden wie in `tools` gesendete behandelt: [Namespaces](cross-format.md#tool-namespaces) werden aufgelöst, [Freiform-Tools](cross-format.md#freiform-tools) werden zu Funktionen, und für eine gehostete Websuche gelten die Regeln des Anbieters. Ein Tool in `functions` behält seinen bloßen Namen, weil Codex Aufrufe dafür ohne Namespace erwartet. Aufrufe kommen unter den Namen von Codex zurück, am Stück und gestreamt. `kaeso-adapted` nennt jedes Item, etwa `additional tools at_…`.
- **Mit `tools`, von Codex.** Der Thread ist zu einem anderen Modell gewechselt: `tools` nennt jedes Tool, das Codex jetzt ausführt, auch als leere Liste, und ein Item mit dem Namespace `functions` ist die Liste des früheren Modells. Die Items werden weggelassen, und `kaeso-left-out` nennt sie als `additional_tools`. Frühere Aufrufe ihrer Tools bleiben im Gespräch ([Tool-Verlauf von Codex](#tool-verlauf)).
- **Mit `tools`, die höchstens eine Websuche enthalten, von Codex.** Die eingebauten Anbieter von Codex für Bedrock und Google halten die aktuelle Liste im Gespräch. Die Tools der Items zählen dann wie ohne `tools`. Zu einem anderen Modell gewechselt ist der Thread nur, wenn vor dem ersten Item eine `developer`-Nachricht steht oder nach dem letzten eine mit `<model_switch>`.
- **Mit `tools`, von einer anderen App.** Die Tools der Items kommen zu denen in `tools` hinzu, und `kaeso-adapted` nennt jedes Item.
- **Ein Tool je Name.** Die eigene Definition der Anfrage gilt vor der eines Items und die eines späteren Items vor der eines früheren. Zuerst kommen die eigenen Tools der Anfrage, dann die der Items in der Reihenfolge des Gesprächs. So behält ein wachsendes Gespräch seinen Anfang im Prompt-Cache.

Ein Item, dessen `tools` sich nicht lesen lässt, wird mit `param: "input"` abgelehnt, außer bei OpenAI, das selbst darüber urteilt. Fixtures: `openai_responses/requests/codex-additional-tools.json` und, nach dem Wechsel zu einem anderen Modell, `codex-additional-tools-model-switch.json`.

Für dieselben Modelle verlangt Codex mit `reasoning.context: "all_turns"`, egal wie sein Anbieter heißt, dass das Modell sein ganzes früheres Reasoning wieder sieht. Modelle ab GPT-5.6 tun das von sich aus. OpenAI, eigene Anbieter und Modelle von OpenAI bei anderen Responses-Anbietern bekommen die Einstellung wie gesendet. Bei einem Gateway-Modell, dem der Katalog keine Familie gibt, entscheidet dort die ID, etwa `gpt-5.6-luna`. Für jedes andere Modell und in jedem anderen Format fällt sie weg und wird in `kaeso-left-out` genannt.

## Agentennachrichten

Wenn Codex Subagenten startet, schreiben sich die Agenten mit `agent_message`-Input-Items: die Aufgabe des Root-Agenten an einen Subagenten (`NEW_TASK`) und die Antworten jedes Agenten, mit einem Pfad als `author` und `recipient`, etwa `/root/request_path`. Nur OpenAI liest sie. Jeder andere Anbieter erhält sie in jedem Format als Nachrichten:

- **Rolle.** Codex behält die Nachrichten, die ein Agent empfangen hat, und bei einem abgezweigten Subagenten auch die, die sein übergeordneter Agent vor der Abzweigung empfangen hat; jede wird deshalb eine `user`-Nachricht. Ältere Versionen, etwa 0.165, behielten auch, was der Root-Agent an einen Subagenten schrieb: Eine Nachricht, an deren Autor eine spätere Agentennachricht gerichtet ist, wird eine `assistant`-Nachricht.
- **Text.** Die `input_text`- und `output_text`-Teile der Nachricht und ihre `encrypted_content`-Teile, in die Codex den Klartext der Aufgabe schreibt. Der eigene Kopf von Codex (`Message Type: …`, `Sender: …`) bleibt am Anfang; ohne ihn beginnt der Text mit `Message from <author> to <recipient>:`.
- **Weggelassen.** Die `id` des Items, die nur OpenAI auflösen kann. Jede Nachricht wird im Header `kaeso-adapted` der Antwort genannt, etwa `agent message amsg_…`.

OpenAI verschlüsselt, was ein GPT-Modell in die Parameter schreibt, die Codex mit `encrypted: true` kennzeichnet: die `message` von `spawn_agent`, `send_message` und `followup_task`. Ein solches `encrypted_content`, eine ununterbrochene Base64-Folge, kann nur OpenAI lesen. Überall sonst gilt:

- **Eine Aufgabe, die der Agent noch vor sich hat oder gerade bearbeitet,** ist `Unsupported`, weil das Modell arbeiten würde, ohne seine Aufgabe zu kennen. Der Fehler nennt die Auswege. Eine Aufgabe (`NEW_TASK`) ist vorbei, sobald auf das, was ein Modell daraus gemacht hat, eine neue Nachricht des Benutzers oder eine neue Aufgabe folgt.
- **Jede andere verschlüsselte Nachricht**, etwa eine erledigte Aufgabe oder eine `MESSAGE` eines Subagenten, behält den Kopf von Codex. Statt ihres Textes steht dort ein Hinweis, dass nur Modelle von OpenAI ihn lesen können. `kaeso-left-out` nennt die Nachricht.

Ein Teil anderen Typs ist `Unsupported`.

Ein API-Schlüssel von OpenAI bekommt die Items wie gesendet. Die Route eines ChatGPT-Abos lehnt sie ab. Ist der Anbieter-Schlüssel ein ChatGPT-Konto, wird deshalb jedes an derselben Stelle zu Items, die diese Route annimmt:

- **Lesbarer Text** wird eine Nachricht, wie oben.
- **Chiffretext** bleibt verschlüsselt. OpenAI liest ihn auch in den Argumenten eines Aufrufs eines der `collaboration`-Tools von Codex. Er geht deshalb als `message` eines `send_message`-Aufrufs, dessen `call_id` aus der `id` des Items entsteht, gefolgt von der Ausgabe des Aufrufs, `Delivered.`, und einer `user`-Nachricht mit dem Kopf von Codex, die auf den Aufruf verweist. Eine Nachricht, die der Agent selbst geschrieben hat, besteht nur aus Aufruf und Ausgabe.
- **Dieselben Bytes in jedem Zug.** Nichts in den umgewandelten Items hängt von der Zeit oder der Anfrage ab, sodass der Anfang des Gesprächs im Prompt-Cache bleibt.

Fixtures: `openai_responses/providers/xai/requests/codex-multi-agent.json` (die erste Anfrage eines Subagenten) und `codex-multi-agent-root.json` (ein späterer Zug des Root-Agenten), mit Chiffretext `openai_responses/requests/codex-subagent-encrypted-task.json`, `codex-root-agent-messages.json` und `codex-subagent-model-switch.json`.

## Text von außen

Codex schreibt Text, dem es nicht vertraut, etwa das Ziel eines Threads (`goal_objective`), einen genehmigten Plan, eine Nachricht aus einem anderen Thread oder die Ausgabe eines Hooks, als `function_call_output`, das keinen Aufruf beantwortet: mit `name` und `namespace`, aber ohne `call_id`. Die Responses-API von OpenAI nimmt das Item an und erhält es wie gesendet. SpaceX lehnt es mit einem 422 ab, das API-Dokument von Azure verlangt `call_id`, und kein anderes Format kennt ein solches Ergebnis. Jeder andere Anbieter erhält es deshalb als `user`-Nachricht:

- **Text.** `<external_goal_objective>…</external_goal_objective>`, so wie Codex selbst es für Modelle ohne diese Items schreibt; der Text bleibt damit als Text von außen gekennzeichnet. Ohne brauchbaren Namen heißt das Tag `external_untrusted_content`. Eine Ausgabe in Teilen behält sie zwischen den Tags, auch Bilder.
- **Stelle.** Dort, wo das Item stand. Zwischen einem Aufruf und seinem Ergebnis rückt es hinter das letzte offene Ergebnis, weil Anbieter Ergebnisse direkt nach ihren Aufrufen erwarten. Eine Nachricht, die der Agent erhalten hat, rückt genauso; eine selbst geschriebene steht vor den Aufrufen, damit die Unterhaltung weiter mit deren Ergebnissen endet.
- **Meldungen eines laufenden Skripts.** Ein Skript, das `exec` von Codex ausführt, kann sich währenddessen melden: mit einem weiteren `custom_tool_call_output` namens `exec` für einen Aufruf, der sein Ergebnis schon hat. Andere Anbieter nehmen ein Ergebnis je Aufruf an, daher wird auch eine Meldung eine Nachricht, `<external_exec>…</external_exec>`.
- **Weggelassen.** `id`, `namespace` und andere Felder, die das Item beschreiben. Jedes Item steht in `kaeso-adapted`, etwa `tool output fco_…`.

MCP-Server und Hooks können eine Ausgabe schreiben, die nur Modelle von OpenAI lesen: einen `encrypted_content`-Teil. Für jeden anderen Anbieter steht an seiner Stelle ein Hinweis, hier und in den Ergebnissen von Aufrufen, und `kaeso-left-out` nennt die Ausgabe. Fixtures: `codex-encrypted-results.json`, `codex-goal.json`, `codex-goal-between-results.json`, `codex-tool-output-parts.json` und `codex-hook-encrypted.json` in `openai_responses/requests`.

## Tool-Suche

Bei vielen Tools, etwa denen mehrerer MCP-Server, nennt Codex nur einige und fügt OpenAIs Tool `tool_search` mit `execution: "client"` hinzu: Codex durchsucht die übrigen selbst und gibt in einem `tool_search_output`-Item zurück, was es findet. OpenAI bekommt alles so, wie es gesendet wurde. Jeder andere Anbieter bekommt es in jedem Format als gewöhnliches Tool:

- **Das Tool** wird eine Funktion namens `tool_search` mit seiner eigenen Beschreibung und seinen Parametern. `kaeso-adapted` nennt es mit seinem Pfad, etwa `tools[3]`.
- **Die Suche im Gespräch** wird ein Aufruf und sein Ergebnis, das die Namen der gefundenen Tools aufzählt.
- **Die gefundenen Tools** kommen nach den Regeln für [`additional_tools`-Items](#tools-im-gesprächsverlauf) zu den Tools der Anfrage, jeder Name einmal. Ohne ein `tool_search`-Tool in der Anfrage bleiben sie draußen, weil `tools` dann jedes Tool nennt, das Codex ausführt.
- **Antworten.** Ein Aufruf von `tool_search` kommt als `tool_search_call`-Item zurück, mit einem Objekt als `arguments` und einer `id`, die mit `tsc_` beginnt. Ein Stream sendet das Item im Ganzen, sobald der Aufruf vollständig ist.

Ein Anbieter ohne Tool-Suche kann Tools nicht nachladen. Er bekommt Funktions-Tools mit `defer_loading: true` sofort und ohne das Feld, das `kaeso-left-out` nennt. Ein `tool_search`, das OpenAI selbst ausführt, fällt mit seinen Aufrufen und Ausgaben weg. Ein Funktions-Tool, das ebenfalls `tool_search` heißt, ist neben dem von Codex `Unsupported`. Fixture: `openai_responses/requests/codex-tool-search.json`.

## Zusammengefasste Gespräche und erzeugte Bilder

OpenAI ersetzt den Anfang eines langen Gesprächs durch ein `compaction`- oder `context_compaction`-Item (`compaction_summary` in älteren Versionen von Codex) und hinterlässt ein erzeugtes Bild als `image_generation_call`. OpenAI bekommt diese Items so, wie sie gesendet wurden, ebenso eigene Anbieter, die ein Proxy vor OpenAI sein können (`ResponsesProfile::openai_items`). Jeder andere Anbieter bekommt in jedem Format an ihrer Stelle:

- **Eine verschlüsselte Zusammenfassung**, die nur OpenAI lesen kann, wird eine `user`-Nachricht, die sagt, dass ein früherer Teil des Gesprächs fehlt. `kaeso-left-out` nennt den Typ des Items. SpaceX bekommt seine eigenen Zusammenfassungen zurück.
- **Eine lesbare Zusammenfassung** wird eine `user`-Nachricht mit ihrem Text, in `kaeso-adapted` genannt, etwa `compaction cmp_…`.
- **Ein Item ohne Zusammenfassung** fällt weg.
- **Ein erzeugtes Bild** wird eine Zeile des Assistenten mit seiner Beschreibung, `[Generated an image: …]`, ohne das Bild. SpaceX bekommt das Item so, wie es gesendet wurde.

Ein `compaction_trigger` verlangt vom Anbieter eine solche Zusammenfassung. Codex sendet es, wenn sein Anbieter `OpenAI` heißt oder `remote_compaction = "v2"` hat. Nur OpenAI kann darauf antworten, daher ist es überall sonst `Unsupported`, mit einer Meldung, die die passende Einstellung nennt. Fixture: `openai_responses/requests/codex-compacted.json`.

## Codex unter dem Namen OpenAI

Codex entscheidet nach dem Namen seines Anbieters, was es sendet. Heißt der Anbieter `OpenAI`, auch wenn `openai_base_url` auf ein Gateway zeigt, schreibt Codex in jede Anfrage Angaben, die nur für OpenAI bestimmt sind, egal welches Modell antwortet. OpenAI bekommt sie wie gesendet, ebenso eigene Anbieter, die ein Proxy vor OpenAI sein können. Jeder andere Anbieter bekommt in jedem Format die Anfrage so, wie Codex sie unter einem anderen Namen schreibt:

- **Was Codex zu einem Item festhält**, `internal_chat_message_metadata_passthrough`, sind sein Zug, sein Zeitpunkt und die Arten seiner Teile. Es fällt weg, und kein Header nennt es, weil nur Codex es liest.
- **`stream_options.reasoning_summary_delivery`**, das bestimmt, wann die Zusammenfassungen des Reasonings kommen, fällt weg und wird in `kaeso-left-out` genannt.
- **Verschlüsselte Tokens**, das `encrypted_content` einer Nachricht oder eines Aufrufs, fallen weg, zusammen mit dem `include`, das sie verlangt, `output.encrypted_content`. Beides wird je einmal genannt. Text und Argumente stehen daneben. Ein anderer Responses-Anbieter bekommt seine eigenen Tokens zurück, außer sie beginnen wie die von OpenAI mit `gAAAAA`.
- **Verschlüsselte Argumente**, die `encrypted_function_args` nennt, werden ein Hinweis, dass nur Modelle von OpenAI sie lesen können, und `kaeso-left-out` nennt den Aufruf, etwa `tool call call_…`.
- **Ein geänderter Effort.** Codex lässt den ersten Effort des Threads in `reasoning.effort` stehen und schreibt jeden späteren als `configuration_update`-Item ins Gespräch. Der Effort des letzten Items wird der der Anfrage und wie jeder andere an die Stufen des Modells angepasst. Das gilt auch für ein ChatGPT-Abo, dessen Route das Item ablehnt. Kennt das Modell des Abos einen solchen Effort nicht, fragt Kaeso den nächsten Schlüssel des Projekts.

Unter jedem Namen des Anbieters sendet Codex im Persistent-Modus den Effort `disabled`, was nicht „nicht nachdenken“ heißt (das ist `none`, wo ein Modell es kann): Kaeso lässt ihn bei jedem Modell weg, außer bei einem eigenen Anbieter, und nennt ihn in `kaeso-left-out`, das Modell antwortet also mit seinem Standard-Effort.

Fixtures: `openai_responses/requests/codex-named-openai.json` und `codex-named-openai-gpt.json`.

## Einstellungen, die bei der Responses API bleiben

Manche Einstellungen, die Codex senden kann, sind für OpenAI gedacht, egal welches Modell antwortet. Jeder Anbieter der Responses API bekommt sie wie gesendet. In jedem anderen Format geht die Anfrage ohne sie weiter, und `kaeso-left-out` nennt jede:

- **`service_tier`** ist `flex` mit `service_tier = "flex"`, egal bei welchem Modell, und `priority` im Fast-Modus von Codex, nur bei einem Modell, dessen Eintrag im Modellkatalog von Codex diese Stufe nennt. Das Modell antwortet mit der Standardgeschwindigkeit und zum Standardpreis seines Anbieters: Der Fast-Modus ist dort also nicht schneller und `flex` nicht billiger. Auch an Anbieter mit eigenen Stufen dieser Art, etwa `flex` bei Groq, gibt Kaeso es nicht weiter, weil deren Preise andere sind. `default`, das Codex nie sendet, bleibt `Unsupported` ([neutrale Werte](sampling.md#neutrale-werte)).
- **`prompt_cache_options`** legt fest, wie lange OpenAI den Prompt-Cache hält. Bei Claude fällt es nicht weg, sondern bestimmt die Dauer von dessen Cache ([Cache-Hinweise](cross-format.md#cache-hinweise)).
- **`access_programs`** nennt Programme von OpenAI, die eine Person gewählt hat. Codex sendet es ohne weitere Einstellung nur an den Anbieter mit der ID `openai`.
- **`request_country`** geht nur bei einer Anmeldung mit ChatGPT mit, an einen Anbieter namens `OpenAI` ohne eigenen Schlüssel.

Gegenüber OpenAI selbst lehnt Kaeso sie weiterhin ab (`Unsupported`), wenn es ein Modell über Chat Completions aufruft, etwa `gpt-5-search-api`: Dort weggelassen, gingen sie auf dem Weg zu dem Anbieter verloren, für den sie gedacht sind.

Ein Modell auf Amazon Bedrock, das über Converse antwortet, bekommt außerdem keinen Effort ([Modelle ohne Aufwandsstufen](reasoning.md#modelle-ohne-aufwandsstufen)). Eine Alias-Route weicht für diesen Effort aus, solange ein späteres Modell ihn annimmt, nicht aber für eine Einstellung oben, die wegfällt.

## Ein Tool-Aufruf nach dem anderen

Codex sendet `parallel_tool_calls: false` für jedes Modell, das sein Katalog nicht nennt. Gemini, Amazon Bedrock und die Chat-Completions-Anbieter, deren Profil das Feld ablehnt, haben keine solche Einstellung. Eine Anfrage im Responses-Format bekommt daher am Ende des System-Prompts einen Satz, der um einen Aufruf nach dem anderen bittet, und `kaeso-adapted` nennt `parallel_tool_calls`. Eine Anfrage ohne Tools geht ohne das Feld hinaus, und `kaeso-left-out` nennt es. Von einer App in einem anderen Format bleibt `false` dort `Unsupported`, weil der Anbieter es nicht zusagen kann.

## Prompt-Cache bei einem ChatGPT-Konto

Die Route von OpenAI für ein ChatGPT-Konto hält eine Unterhaltung über zwei Header, die Codex sendet, bei ihrem Prompt-Cache, nicht über `prompt_cache_key` ([openai/codex#44862](https://github.com/openai/codex/pull/44862)). Das Gateway sendet beide nur für ein ChatGPT-Konto:

- `session-id`: eine UUID, abgeleitet mit dem Schlüssel der Installation aus dem Aufrufer, dem Projekt, dem Anbieter-Schlüssel und dem, was die Unterhaltung benennt. Das ist die eigene `session-id` von Codex, sonst der `prompt_cache_key` der Anfrage (`openai_responses::prompt_cache_key`), sonst die Client-Sitzung jeder anderen App. Dieselbe Unterhaltung behält ihren Wert, wenn das Token des Kontos erneuert wird und wenn das Gateway neu startet; ein ersetzter Schlüssel erhält einen anderen.
- `x-codex-turn-state`: was eine Antwort der Route ausgibt. Eine Responses-App erhält ihn versiegelt für denselben Aufrufer, dasselbe Projekt und denselben Anbieter-Schlüssel. Das Gateway öffnet ihn, wenn die App ihn zurücksendet, und lässt weg, was sich nicht öffnen lässt. Ein Wert, der versiegelt länger als 2 KiB wäre, wird nicht ausgegeben, weil Proxys vor Kaeso die Header einer Antwort begrenzen.

Der Aufrufer ist, wem der Kaeso-Schlüssel gehört, ein Mitglied oder ein Dienstkonto. Eine App, die viele Menschen mit einem Schlüssel bedient, ist ein Aufrufer, und gleiche Kennungen ihrer Nutzer benennen dieselbe Unterhaltung.

Die Route nennt die Sitzung, nach der sie ging, als `prompt_cache_key` der Antwort, und ein Fehler kann beide Werte zitieren. Das Gateway nimmt beide heraus, sobald die Antwort eintrifft (`openai_responses::AnswerFilter`), bevor ein Guardrail, der Antwort-Cache, das Anfrageprotokoll, ein Trace oder die App sie erhält. Einen zitierten `x-codex-turn-state`, der mit JSON-Escapes geschrieben ist oder weniger als 16 Zeichen hat, erkennt es nicht. Im Feld steht der `prompt_cache_key`, den die App gesendet hat, oder das Feld entfällt, wenn sie keinen gesendet hat, in Streams wie in ganzen Antworten. In einem Stream sieht es jedes Event an, außer denen, die auf `.delta` enden, etwa `response.output_text.delta`: Sie tragen die Ausgabe in Stücken und gehen durch, wie sie kamen.
