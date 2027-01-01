---
title: Reasoning über Formate hinweg
nav: Reasoning
description: Wie die Codecs Reasoning, seine Einstellungen und seine Signaturen zwischen den API-Formaten weitergeben.
order: 3
---

Anthropic signiert seine Thinking-Blöcke, OpenAI verschlüsselt seine Reasoning-Items, und Gemini setzt Thought Signatures auf die Parts seiner Antworten. Opakes Reasoning (Signaturen, verschlüsselter Inhalt, Item-IDs) wird immer nur an einen Anbieter zurückgespielt, der es prüfen kann. Das sind der Dialekt und der Anbieter, die es ausgegeben haben, oder für das Thinking eines Claude-Modells jede Plattform, die Claude anbietet ([Signaturen über Modelle hinweg](#signaturen-über-modelle-hinweg)).

## Welches Reasoning zurückgespielt wird

- **In Anfragen** werden lesbarer Reasoning-Text und Zusammenfassungen, die an einen anderen Dialekt gehen, als Hinweis weggelassen. Der [Reasoning-Blob](#reasoning-blobs) daneben stellt den Originalblock wieder her, wenn die Unterhaltung zu ihrem Anbieter zurückkehrt.
- **Ohne Signatur** geht ein Anthropic-`thinking`-Block, der aus Anthropic Messages gelesen wurde, so zurück, wie er ankam, in Anfragen und Antworten. Eine fehlende `signature` bleibt fehlend, und `signature: ""` bleibt `""`. Ein Claude-Modell bekommt keinen solchen Block, da Claude sie ablehnt ([Thinking, das Claude ablehnt](#thinking-das-claude-ablehnt)). Unsigniertes Anthropic-Reasoning, das nicht aus Anthropic Messages gelesen wurde, etwa ein von Code gebauter Block, hat nichts zum Zurückspielen und wird weggelassen.
- **In Antworten** wird Reasoning eines anderen Dialekts in der Reasoning-Form der App gezeigt, wo diese eine hat. Dort reist der Originalblock in einem Reasoning-Blob mit, sodass es in der nächsten Runde wieder seinen Ursprung erreicht. Apps von OpenAI Chat haben keine solche Form, daher bewahrt das Gateway ihr Reasoning zwischen den Runden auf.

## Aufwand und Budget

Reasoning-Einstellungen werden zwischen einer Aufwandsstufe und einem Token-Budget umgerechnet:

| Von | Nach | Wird zu |
| --- | --- | --- |
| Aufwand `none` | Anthropic | Kein `thinking`, der Standard bei Anthropic; Modelle, die ohne es denken, tun das weiterhin |
| Aufwand `low` bis `max` | Anthropic-Modell mit adaptivem Thinking | Adaptives Thinking mit diesem Aufwand |
| Aufwand `low` bis `max` | Anthropic-Modell ohne adaptives Thinking | `enabled`-Thinking mit einem Budget aus der Tabelle unten |
| Nur ein Budget | Anthropic | `enabled`-Thinking mit diesem Budget |
| Nur ein Budget | Claude Opus 4.7 und neuer, die Budgets ablehnen | Adaptives Thinking mit dem Aufwand, für den das Budget steht (Tabelle unten), sofern die Anfrage keinen Aufwand nennt; beim Aufwand `none` Thinking aus |
| Ein Anthropic-Budget | OpenAI | Ein Aufwand aus der Tabelle unten |
| Anthropic `thinking: {type: "disabled"}` | OpenAI | Aufwand `none` |
| Aufwand `minimal` bis `high` | Gemini | `thinkingLevel` mit dieser Stufe; `xhigh` und `max` werden zu `XHIGH` für ein Modell, das es annimmt, sonst zu `HIGH` |
| Nur ein Budget | Gemini | `thinkingBudget` mit diesem Budget, das Gemini 3 auf die nächstliegende Stufe abbildet |
| Aufwand `none` oder Thinking aus | Gemini | `thinkingBudget: 0` |
| Adaptives Thinking ohne Aufwand | Gemini | `thinkingBudget: -1`, dynamisches Thinking |

Beide OpenAI-Dialekte dokumentieren `none` als niedrigsten Wert ihres gemeinsamen Enums `ReasoningEffort`, daher hat abgeschaltetes Thinking von Anthropic eine Entsprechung, außer bei einem Modell, das immer Reasoning nutzt ([Modelle, die immer Reasoning nutzen](#modelle-die-immer-reasoning-nutzen)). Die Aufwandsstufe `minimal` hat keine Zeile und bleibt für Anthropic `Unsupported`.

Die Umrechnung steckt in `kaeso_codecs::cross::reasoning_map`.

| Anthropic `budget_tokens` | OpenAI-Aufwand |
| --- | --- |
| unter 4.096 | `low` |
| 4.096 bis 16.383 | `medium` |
| 16.384 und mehr | `high` |

Ein ausdrücklicher Aufwand in derselben Anfrage hat Vorrang vor dem Budget. Wird das Budget zu einem Aufwand, den das Modell nicht unter seinen Aufwandsstufen führt, lehnt das Gateway die Anfrage ab, bevor es sie sendet.

Die Ablehnung nennt `thinking.budget_tokens` und das nächste Budget, das zu einer Stufe des Modells führt. Führt keines dazu, bittet sie stattdessen darum, das Thinking auszuschalten. So kennt etwa `mistral-small-latest` nur `none` und `high` und braucht daher ein `budget_tokens` von 16.384 oder mehr.

| OpenAI-Aufwand | Anthropic `budget_tokens` |
| --- | --- |
| `low` | 2.048 |
| `medium` | 8.192 |
| `high`, `xhigh`, `max` | 24.576 |

Diese Tabelle gilt nur, wenn das Zielmodell kein adaptives Thinking hat (Claude 4.5 und älter). Das Gateway gibt das mit `EgressCtx::adaptive_thinking = Some(false)` aus dem Feld `adaptive_thinking` des Katalogs an; Claude 4.7 und neuer lehnen `enabled`-Thinking ab und bekommen stattdessen adaptives Thinking mit dem Aufwand.

Das Budget wird dann an die Regeln von Anthropic angepasst: mindestens 1.024 und kleiner als `max_tokens`, also `max_tokens − 1`, wenn das kleiner ist. Ist `max_tokens` 1.024 oder kleiner, gibt es kein gültiges Budget, daher wird `max_tokens` um 1.024 erhöht und das Budget ist 1.024: Die App behält ihr eigenes `max_tokens` für die Antwort. `reasoning_map::budget_within` übernimmt Anpassen und Erhöhen, `reasoning_map::fit_budget` nur das Anpassen.

Die erste Quelle ist das Enum `ReasoningEffort` von OpenAI in der OpenAPI-Spezifikation: `none`, `minimal`, `low`, `medium`, `high`, `xhigh` und `max`, wobei nicht jedes Modell jeden Wert unterstützt. Die zweite ist die Seite [Extended Thinking](https://platform.claude.com/docs/en/build-with-claude/extended-thinking) von Anthropic. Dort steht, dass `budget_tokens` mindestens 1.024 und kleiner als `max_tokens` ist. Außerdem steht dort, dass es adaptives Thinking bei Claude Sonnet 4.5, Opus 4.5, Haiku 4.5 und früheren Claude-4-Modellen nicht gibt.

## Modelle ohne Aufwandsstufen

Claude Code sendet `output_config.effort` und adaptives Denken, Codex sendet `reasoning.effort`, und zwar bei jeder Anfrage, ohne Schalter pro Modell. Lehnte das Gateway sie ab, wäre aus diesen Apps kein Modell ohne Aufwandsstufen nutzbar. Deshalb lässt das Gateway Folgendes weg, statt die Anfrage abzulehnen:

- eine Aufwandsstufe außer `none` für ein Modell, dessen Katalogeintrag keine Aufwandsstufen nennt oder das kein Reasoning nutzt;
- eine Aufwandsstufe außer `none` für ein Modell auf Amazon Bedrock, das über [Converse](bedrock-converse.md) antwortet, egal welche Stufen sein Katalogeintrag nennt: Jede Modellfamilie nimmt sie dort in einem eigenen Feld an, das Kaeso noch nicht schreibt. Die Modelle mit Stufen, Claude Opus 4.5 und 4.6, Claude Sonnet 4.6 und Amazon Nova 2 Lite, denken nur, wenn eine Anfrage das Denken einschaltet, antworten also ohne Denken. [Der Aufwand von Claude](https://platform.claude.com/docs/en/build-with-claude/effort) bestimmt auch, wie viel Claude schreibt und wie viele Tools es aufruft, mit oder ohne Denken. Ohne Angabe antworten diese Claude-Modelle mit `high`, `low` spart also nichts. In einer Alias-Route lehnt der Schritt die Stufe dagegen ab, solange die Anfrage auf ein späteres Modell [ausweichen](../../concepts/alias-routes.md#fallbacks) kann, das sie annimmt;
- adaptives Denken für ein Modell, das kein Reasoning nutzt, denn adaptives Denken erlaubt einem Modell, ohne Denken zu antworten.

Das Modell antwortet so, wie es ohne die Einstellung antworten würde. Jede weggelassene Einstellung nennt der Header `kaeso-left-out` der Antwort mit dem Feld der App, etwa `output_config.effort` oder `thinking`, ebenso das Log des Gateways; ein protokollierter Anfrage-Body behält die Einstellungen der App. Das Gateway tut das vor dem Kodieren, also auch innerhalb eines Formats.

Eine Aufwandsstufe, die ein Modell mit Aufwandsstufen nicht nennt, wird zur nächstgelegenen Stufe, die es nennt, etwa `low` für `medium` bei `kimi-k3` (`low`, `high`, `max`): bei Gleichstand die niedrigere, nie `none`, das das Reasoning abschalten würde. Ein Modell, das nur `none` und `default` nennt, etwa `qwen/qwen3.6-27b` bei Groq, erhält `default`, die eigene Stufe des Anbieters. Adaptives Denken für ein Claude-Modell ohne adaptives Denken, etwa Claude Haiku 4.5, wird zu `enabled`-Denken mit dem Budget, für das die Aufwandsstufe steht ([Aufwand und Budget](#aufwand-und-budget)), 8.192 Token ohne Aufwandsstufe, und zu abgeschaltetem Denken bei `none`. Umgekehrt wird ein Denk-Budget für Claude Opus 4.7 und neuer, die Budgets ablehnen, etwa das `thinkingBudget` einer Gemini-App, zu adaptivem Denken mit der Aufwandsstufe, für die das Budget steht. Der Katalog verzeichnet diese Modelle als Modelle, die nur die Standardtemperatur annehmen, da Anthropic Sampling-Einstellungen und Budgets mit denselben Modellen abgeschafft hat; Claude 4.6 nimmt Budgets weiter an. Diese Änderungen nennt der Header `kaeso-adapted` der Antwort mit dem Feld der App, etwa `output_config.effort`, `thinking` oder `generationConfig.thinkingConfig`. Die Aufwandsstufe, die Claude Code in `output_config` seiner Systemnachrichten mitten im Gespräch wiederholt, folgt der der Anfrage: Sie ändert sich mit ihr und wird mit ihr als `messages[i].output_config.effort` weggelassen. Weiterhin lehnt das Gateway eine Aufwandsstufe ab, die es nicht kennt, sowie `enabled`-Denken und ein Denk-Budget für ein Modell, das kein Reasoning nutzt.

## Modelle, die immer Reasoning nutzen

Manche Modelle nutzen immer Reasoning und nennen `none` nicht unter ihren Aufwandsstufen, etwa GPT-OSS (`low`, `medium`, `high`) und Kimi K3 (`low`, `high`, `max`). Ihre Anbieter lehnen `reasoning_effort: "none"` ab. Schaltet eine App das Thinking ab, mit `thinking: {type: "disabled"}` von Anthropic oder der Aufwandsstufe `none`, sendet das Gateway stattdessen die niedrigste Aufwandsstufe des Modells. So denkt das Modell am wenigsten, was der Anfrage der App am nächsten kommt.

Der Header `kaeso-adapted` der Antwort nennt die Änderung mit dem Feld der App, etwa `thinking` oder `reasoning_effort`. Das Gateway tut das vor dem Kodieren, es gilt also auch innerhalb eines Formats. Claude-Modelle schalten das Thinking selbst ab, und ein Modell, das `none` nennt, bekommt `none`.

## Lesbares Reasoning und Zusammenfassungen

`reasoning.summary` und `reasoning.include_encrypted` sind über Dialekte hinweg Hinweise: Sie steuern nur, welches Reasoning zurückkommt, und werden daher weggelassen, wo das Ziel keine Entsprechung hat. Codex sendet beide bei jeder Anfrage.

OpenAI liefert lesbares Reasoning nur, wenn die Anfrage `reasoning.summary` setzt, und Claude Opus 4.7 und neuer liefern Thinking-Blöcke mit leerem Text, außer die Anfrage setzt `thinking.display: "summarized"`. Daher gilt, außer bei der Token-Zählung:

- eine Anfrage aus einem anderen Dialekt mit Reasoning-Zusammenfassung (`auto`, `concise`, `detailed`), oder eine Chat-Completions-Anfrage mit OpenRouters `reasoning`-Objekt ohne `exclude: true`, und eingeschaltetem Thinking geht mit `display: "summarized"` an Anthropic. Ebenso eine Chat-Completions-Anfrage mit einem `reasoning_effort` außer `none`, aber nur an ein Claude-Modell;
- eine Anfrage im Format Anthropic Messages mit eingeschaltetem Thinking (`enabled`, `adaptive` oder ein Aufwand außer `none`) und einem `display` außer `omitted`, oder eine Chat-Completions-Anfrage mit OpenRouters `reasoning`-Objekt ohne `exclude: true`, geht mit `summary: "auto"` an OpenAI Responses.

Das Gateway teilt den Encodern außerdem mit, ob das Zielmodell Reasoning beherrscht (`EgressCtx::reasoning`, aus dem Feld `reasoning` des Katalogs). Bei `Some(true)`:

- schaltet eine Zusammenfassung ohne Aufwand, Modus oder Budget (OpenAI `reasoning: {summary: "auto"}`) das Thinking von Anthropic in der Standardtiefe des Modells ein. Das ist adaptives Thinking ohne Aufwand oder das Budget für `medium`, den Standardaufwand von OpenAI;
- zählen Anthropic-Thinking `adaptive` und OpenRouters `reasoning: {enabled: true}` ohne Aufwand für OpenAI Responses als Reasoning: Sie fordern `include: ["reasoning.encrypted_content"]` an und, außer bei `exclude: true` oder `display: "omitted"`, eine Zusammenfassung.

Gemini liefert Thoughts nur mit `includeThoughts: true`. Eine Anfrage aus einem anderen Dialekt bekommt es mit einer Reasoning-Zusammenfassung, mit Anthropic-Thinking, dessen `display` nicht `omitted` ist, oder mit OpenRouters `reasoning`-Objekt auf Chat Completions ohne `exclude: true` ([Gemini API](gemini.md#thinking)).

Anfragen ohne Reasoning-Einstellungen, der Aufwand `none` und Modelle, die kein Reasoning beherrschen oder unbekannt sind, bekommen nie Reasoning eingeschaltet. Chat-Apps ohne Reasoning-Einstellungen fordern keine Zusammenfassungen an und sehen kein Reasoning. Chat-Apps, die einen `reasoning_effort` außer `none` senden, erhalten Claudes Thinking-Zusammenfassungen und lesbares Reasoning anderer Formate in `message.reasoning_content` und gestreamtem `delta.reasoning_content`. DeepSeek, vLLM und die Grok Build TUI nutzen dieses Feld. Claude berechnet mit und ohne Zusammenfassungen dieselben Thinking-Tokens. OpenAI-Responses-Ziele erhalten für diese Apps keine Zusammenfassung, weil OpenAI Zusammenfassungen für nicht verifizierte Organisationen ablehnt. Chat-Apps mit OpenRouters `reasoning`-Objekt ohne `exclude: true` erhalten lesbares Reasoning in `message.reasoning` und `delta.reasoning`. Mit `exclude: true` werden keine Zusammenfassungen angefordert und Reasoning bleibt in Chat- und Responses-Antworten verborgen, während `reasoning_tokens` erhalten bleiben.

Anbieter, die Chat Completions bereitstellen, liefern lesbares Reasoning in einem eigenen Feld, etwa DeepSeeks `reasoning_content` oder Groqs `reasoning`, ohne dass eine Zusammenfassung angefordert wird. Ihr Chat-Profil nennt das Feld (`reasoning_fields`, [Anbieterprofile](openai-chat-providers.md#anbieterprofile)), sodass das Reasoning zu einem KPP-Reasoning-Block wird: Apps von Anthropic Messages erhalten es als `thinking`-Block und Apps von Responses als Reasoning-Item mit Zusammenfassung, jeweils mit dem ursprünglichen Block in einem [Reasoning-Blob](#reasoning-blobs).

## Thinking und Sampling

Sampling-Einstellungen und erzwungene Tools sind in OpenAI-Apps alltäglich. Schaltet Kaeso das Thinking für eine Anfrage aus einem anderen Dialekt ein, passt es daher an, was Anthropic neben Thinking verbietet, statt die Anfrage abzulehnen:

- `temperature`, `top_p` und `top_k` werden weggelassen. Anthropic lehnt `temperature` und `top_k` mit Thinking ab und begrenzt `top_p` auf 0,95 bis 1, und Claude Opus 4.7 und neuer lehnen jeden Wert ab, der nicht dem Standard entspricht.
- `enabled`-Thinking wird nicht mit einem erzwungenen Tool (`tool_choice` `required` oder ein benanntes Tool) gesendet, einer Kombination, die Anthropic ablehnt. Wo Anthropic erzwungene Tools akzeptiert, bei adaptivem Thinking, beginnt die Antwort mit dem Tool-Aufruf und enthält ohnehin kein Thinking, daher geht nichts verloren. Ein erzwungenes Tool mit adaptivem Thinking wird unverändert gesendet.

Die eigenen Einstellungen einer Anthropic-App werden so gesendet, wie sie ankamen.

## Tool-Runden ohne Thinking

Anthropic lehnt eine Anfrage mit `enabled`-Thinking ab, deren letzte Assistentenrunde Tool-Aufrufe ohne vorangehenden, zurückspielbaren Thinking-Block gemacht hat. Der Block muss signiert oder redigiert sein, und die Ablehnung lautet „a final assistant message must start with a thinking block“. Eine solche Anfrage geht für diese Runde ohne `thinking` an Anthropic. Adaptives Thinking bleibt erhalten, weil adaptive Modelle den führenden Thinking-Block nicht brauchen.

Da Reasoning mit der Unterhaltung mitreist, ist das selten. Es kommt trotzdem in drei Fällen vor:

- Die Runde stammt wirklich von einem anderen Anbieter, nach einem Modellwechsel mitten in einer Tool-Schleife.
- Die App hat das Reasoning-Item, den Thinking-Block oder den Blob weggelassen.
- Das Gateway hat das Reasoning einer Chat-App nicht mehr, weil es abgelaufen ist oder ein anderer API-Schlüssel die Runde gesendet hat.

## Reasoning über Runden hinweg

Ohne Hilfe würde jede Runde einer Tool-Schleife, in der eine App das Modell eines anderen Anbieters nutzt, das Reasoning dieses Modells verlieren. Budget-Thinking würde in jeder Folgerunde abgeschaltet, und adaptives Thinking würde verlieren, was es zuvor überlegt hat. `kaeso_codecs::continuity` lässt Reasoning mit der Unterhaltung mitreisen, für Responses- und Anthropic-Apps in einem Blob, für Chat-Apps im Gateway.

### Reasoning-Blobs

Für Apps von OpenAI Responses und Anthropic Messages verpackt KPP den ganzen Reasoning-Block eines anderen Dialekts in einen Reasoning-Blob. Das umfasst lesbaren Text, Zusammenfassungen, Signatur, verschlüsselten Inhalt, redigierte Daten und die Item-ID. Der Blob ist `continuity::REASONING_BLOB_PREFIX` (`kpp:reasoning:v1:`), gefolgt vom KPP-JSON des Blocks in base64url ohne Padding, ohne Form-Markierungen.

| App | Bekommt | Blob steckt in |
| --- | --- | --- |
| OpenAI Responses | Ein Reasoning-Item mit einer ID `rs_kaeso_…` und dem Thinking als einem einzigen Zusammenfassungstext, gestreamt als `response.reasoning_summary_*`-Events | `encrypted_content` |
| Anthropic Messages | Einen `thinking`-Block mit den Zusammenfassungen und dem Reasoning-Text als Thinking, Absätze durch eine Leerzeile getrennt | `signature`, gestreamt als ein einziges `signature_delta`, wenn der Block stoppt |

Gemini-Apps bekommen keinen Blob: Das SDK `google-genai` liest `thoughtSignature` als Base64, und das Präfix ist kein Base64. Ihr Reasoning fällt weg wie bei Apps von OpenAI Chat.

Beide Anfrage-Decoder erkennen einen Blob, wo immer er steht (`continuity::unwrap_reasoning`), und stellen den Originalblock mit seinem Ursprung wieder her. Die Encoder spielen ihn dann wie jedes andere Reasoning an seinen eigenen Dialekt und Anbieter zurück.

- **Immer gesendet.** Der Blob wird gesendet, ob die App `include: ["reasoning.encrypted_content"]` angefordert hat oder nicht, und unabhängig von ihrer Einstellung für `store`. Kaeso speichert nichts, und die Agent-Schleifen der SDKs senden Ausgabe-Items und Content-Blöcke so zurück, wie sie ankamen. Zu diesen Schleifen gehören `to_input_list()` von openai-agents, Codex, Claude Code und der Tool Runner von Anthropic.
- **Der Blob hat Vorrang.** Er enthält den lesbaren Text ein zweites Mal, weil er den Block exakt wiederherstellen muss (Anthropic prüft den Thinking-Text gegen seine Signatur). Apps können die lesbare Kopie bearbeiten oder weglassen. Sendet eine App beides zurück, hat der Blob Vorrang.
- **Nie mit Daten des Anbieters verwechselt.** Das Präfix enthält `:`, das weder im base64-Alphabet der Anthropic-Signaturen noch im base64url-Alphabet des verschlüsselten Inhalts von OpenAI vorkommt. Ein Wert mit dem Präfix, der sich nicht dekodieren lässt, bleibt als opake Daten des Anbieters erhalten, und der Anbieter lehnt ihn dann ab, sodass nichts stillschweigend wegfällt.
- **Von Kaeso weder verschlüsselt noch signiert.** Er enthält, was die App schon gesehen hat, und Daten, die nur der ausgebende Anbieter prüfen kann.

Auch Reasoning im eigenen Dialekt der App reist in einem Blob, wenn ein anderer als der Hersteller des Formats es geschrieben hat ([Versiegeltes Reasoning](#versiegeltes-reasoning)).

Anfragen aus anderen Dialekten fordern bei OpenAI Responses `include: ["reasoning.encrypted_content"]` an, wenn sie einen Aufwand außer `none` oder ein Thinking-Budget setzen. Sie fordern es auch an, wenn sie das Thinking für ein Modell einschalten, von dem das Gateway weiß, dass es Reasoning beherrscht ([Lesbares Reasoning und Zusammenfassungen](#lesbares-reasoning-und-zusammenfassungen)). Sonst kann Kaeso nicht erkennen, ob das Modell Reasoning beherrscht, und OpenAI lehnt verschlüsseltes Reasoning für Modelle ab, die keines beherrschen. Da diese Anfragen `store: false` tragen ([Speicherung und IDs bei Responses](cross-format.md#speicherung-und-ids-bei-responses)), wird Reasoning ohne verschlüsselten Inhalt nicht an OpenAI gesendet, das seine Item-ID nicht auflösen könnte.

### Vom Gateway aufbewahrtes Reasoning

Chat Completions hat kein Feld für Reasoning, und KPP erfindet keines. Die Antwort lässt das Reasoning weg, und das Gateway bewahrt es auf, mit den Tool-Aufrufen als Schlüssel, denen es vorausging. Tool-Aufruf-IDs sind eindeutig, werden vom Anbieter vergeben und von jedem Chat-Client zurückgesendet, daher eignen sie sich als Schlüssel für das Reasoning, ohne das Format der App zu ändern. Dasselbe tut das Gateway für Gemini-Apps, deren Modell ein anderes Format spricht (`kaeso_server::services::continuity::applies`), weil ein Thought-Part von Gemini keinen [Reasoning-Blob](#reasoning-blobs) tragen kann.

1. Nach einer Antwort liefern `continuity::reasoning_for_tool_calls` (bei einer vollständigen Antwort) oder ein `continuity::ReasoningCollector` (bei einem Stream) ein `CarriedReasoning` pro Tool-Aufruf, dem zurückspielbares Reasoning vorausging: signiertes oder redigiertes Thinking von Anthropic, verschlüsseltes Reasoning von OpenAI oder eine Thought Signature von Gemini. Reasoning nach dem letzten Tool-Aufruf wird nicht aufbewahrt.
2. Das Gateway speichert die Einträge für `KAESO_CONTINUITY_REASONING_TTL` (standardmäßig eine Stunde) in Valkey, verschlüsselt mit dem Hauptschlüssel. Es gibt sie nur an Anfragen mit dem API-Schlüssel zurück, der die Anfrage gestellt hat.
3. Bei der nächsten Anfrage der App, nach dem Dekodieren und vor `check` und dem Kodieren, listet `continuity::tool_calls_missing_reasoning` die nachzuschlagenden Tool-Aufruf-IDs auf. `continuity::restore_reasoning` setzt das Gefundene dann wieder in die Assistentenrunden ein. Reasoning für den ersten Tool-Aufruf einer Runde kommt an den Anfang der Runde, Reasoning für einen späteren Aufruf direkt hinter den vorherigen Aufruf. Reasoning wird nur in eine Runde der App zurückgesetzt, die genau die Tool-Aufrufe der Antwort enthält, aus der es stammt (`CarriedReasoning::turn_calls`), denn Anthropic bindet Denken an die Runde, die es erzeugt hat; eine App, die zwei Antworten zu einer Runde zusammengefasst hat, erhält sie ohne. Runden, die bereits Reasoning enthalten, bleiben unverändert.

Die Encoder spielen wiederhergestellte Blöcke nur an ihren eigenen Anbieter zurück. Für Anthropic bittet eine Anfrage, die sie zurückspielt, Anthropic, einen Block zu verwerfen, dessen Unterhaltung sich geändert hat, statt die Anfrage abzulehnen ([Anthropic Messages](anthropic-messages.md)).

Eine Responses-App, die kein `store: false` sendet, kann mit `item_reference`-Items auf das Reasoning und die Nachrichten einer Antwort zeigen, statt sie zurückzusenden. Für eine solche App bewahrt das Gateway jeden Reasoning-Block vor einem Tool-Aufruf auf (`continuity::items_for_tool_calls`, `ReasoningCollector::every`), also die, die ihre Antwort als Reasoning-Items trug, signiert oder nicht, denn DeepSeek zum Beispiel braucht sein einfaches Reasoning zurück. Außerdem bewahrt es den Text direkt vor jedem Aufruf als reinen Text auf, eine Liste von Teilen je Nachrichten-Item (`CarriedReasoning::messages`), wo das Projekt beim Anbieter gespeicherte Antworten erlaubt (`Carry::text`); Text nach dem letzten Aufruf nicht. Der Responses-Decoder liest ein `item_reference` auf ein Reasoning-Item als `Block::Reasoning` und eines auf eine Nachricht als leeren `Block::Text`, der dafür steht (`openai_responses::reference`). Den Text setzt das Gateway zuerst ein (`continuity::resolve_message_references`), vor den Guardrails der Anfrage, die ihn wie jeden anderen Text prüfen. Die Verweise vor einem Aufruf nehmen den Text, der direkt vor diesem Aufruf aufbewahrt wurde. `continuity::resolve_kept_references` setzt das aufbewahrte Reasoning der Tool-Aufrufe des Zugs vor jeden Aufruf und jede aufbewahrte Nachricht der Reihe nach dort ein, wo ihr Verweis steht. Verweise auf Reasoning in Zügen ohne Tool-Aufrufe lässt es weg. Es nennt den ersten Verweis, für den es nichts hat (`continuity::Unresolved`); diesen lehnt das Gateway ab: Reasoning oder Text, der nicht aufbewahrt ist, oder eine Nachricht außerhalb eines Tool-Zugs. Ein Responses-Anbieter, der von der Anfrage nichts aufbewahrt, könnte Reasoning nur über die ID nachschlagen; aufbewahrtes Reasoning ohne Text und ohne verschlüsselten Inhalt beantwortet dort seinen Verweis, wird aber nicht gesendet.

## Signaturen über Modelle hinweg

Jeder Reasoning-Block hält fest, woher er stammt: seinen Dialekt, seinen Anbieter und die Modellfamilie aus dem Katalog, etwa `claude-opus` oder `deepseek-flash` (`Origin::family`). Das Gateway setzt die Familie bei jeder Anfrage aus KPMR (`EgressCtx::with_family`). Ein Block geht dann nur an ein Modell zurück, das ihn prüfen kann (`cross::reasoning_replayable`):

| Reasoning von | Geht zurück an |
| --- | --- |
| einem Claude-Modell | jedes Claude-Modell auf jeder Plattform: Anthropic, Amazon Bedrock, Google Cloud oder ein Gateway, das Claude anbietet |
| einem anderen Modell | seinen eigenen Anbieter, nie an ein Claude-Modell |
| einer App, ohne festgehaltene Herkunft | jeden Anbieter seines Dialekts |

Anthropic dokumentiert, dass Thinking-Signaturen auf jeder Plattform funktionieren, die Claude anbietet. Ein Claude-Modell verwirft Blöcke eines anderen Claude-Modells, die es nicht lesen kann, ohne die Anfrage abzulehnen. Eine Signatur, die es nicht entschlüsseln kann, beantwortet es dagegen immer mit 400 ([Thinking](https://platform.claude.com/docs/en/build-with-claude/thinking#thinking-encryption)).

### Versiegeltes Reasoning

Eine App sendet zurück, was sie bekommen hat, ohne zu wissen, wer es geschrieben hat. Rohe Daten in der `signature` einer Anthropic-Messages-App gelten daher als die von Claude, im `encrypted_content` einer OpenAI-Responses-App als die von OpenAI. Reasoning im eigenen Dialekt der App, das ein anderes Modell geschrieben hat, erreicht die App deshalb versiegelt (`ReplyPolicy::Seal`, `cross::sealed_reasoning`):

- Für Anthropic-Messages-Apps signiertes Thinking eines Modells, das nicht Claude ist, etwa das von DeepSeek oder Kimi über deren Messages-APIs. Ein Modell, dem der Katalog keine Familie gibt, gilt bei jedem Anbieter als solches, der Claude nie anbietet, auch bei den [lokalen Servern](../../console/model-servers.md) (`without_claude()`). Auf einer Plattform, die Claude anbietet, und bei einem eigenen Anbieter ohne Server bleibt seine Signatur, wie sie kam, denn sie kann von Claude sein.
- Für OpenAI-Responses-Apps Reasoning mit verschlüsseltem Inhalt von einem anderen Anbieter als OpenAI, etwa von xAI.

Ein versiegelter Block sieht aus, wie der Anbieter ihn geschickt hat, nur ist seine Signatur oder sein verschlüsselter Inhalt ein [Reasoning-Blob](#reasoning-blobs). Die Decoder für Anfragen stellen daraus das Original wieder her, das dann nur an seinen eigenen Anbieter zurückgeht, und in OpenAI Responses nur an ein Modell des Herstellers, der es geschrieben hat: OpenAI, Anthropic, xAI oder ein anderer, nach der Familie im Katalog. Bei einem Gateway bekommen GPT und Grok also nie das Reasoning des jeweils anderen. Ein Modell ohne Familie kann von jedem Hersteller sein. Es bekommt, was die anderen Modelle seines Anbieters geschrieben haben, und diese bekommen seines. Thinking ohne Signatur hat nichts zu versiegeln und geht so, wie es kam. Ein Stream mit versiegeltem Reasoning wird nicht unverändert durchgereicht (`passthrough::for_stream`).

Eine App kann den Blob in das Feld eines anderen Formats verschieben. Die Grok Build TUI (früher Cursor CLI) tut das: Nach einem Wechsel von Grok zu Claude sendet sie den `encrypted_content` jedes Reasoning-Items von Grok als `signature` eines Thinking-Blocks. Kaeso erkennt dort seinen Blob, und das Reasoning wird für Claude weggelassen.

Der Rückweg verläuft genauso: Nach einem Wechsel von Claude zu Grok sendet die TUI jede `signature` eines Thinking-Blocks von Claude als `encrypted_content` eines Reasoning-Items. Ein Anbieter, dessen Reasoning die Apps versiegelt erreicht, hat rohen verschlüsselten Inhalt, den eine App sendet, nie geschrieben. Eine Anfrage an ihn lässt ein solches Item daher weg, statt 400 „Could not decrypt the provided encrypted_content“ zu bekommen. OpenAI antwortet auf Inhalt, den es nicht entschlüsseln kann, mit 400 `invalid_encrypted_content` und bekommt daher nur, was von ihm selbst sein kann: ein Fernet-Token oder eine andere ununterbrochene Folge von mindestens 64 Base64-Zeichen. Klartext, wie ihn Ollama dort schreibt, bleibt weg.

Was ein GPT-Modell eines Gateways oder Grok verschlüsselt, lässt sich nicht von dem unterscheiden, was OpenAI verschlüsselt, und nur der Anbieter, der es geschrieben hat, kann es lesen. Ein Modell, dem der Katalog keine Familie gibt, etwa ein Azure-Deployment mit eigenem Namen oder ein von Hand hinzugefügtes Grok-Modell, gilt deshalb bei jedem Responses-Anbieter außer OpenAI als anderes Modell: Sein Reasoning erreicht die Apps versiegelt, und unversiegelten verschlüsselten Inhalt bekommt es nicht. In einem Stream nennen die Modelle von OpenAI diesen Inhalt schon in `response.output_item.added`; dort fällt er weg, und nur das fertige Item trägt das Siegel. Die Nachrichten und Aufrufe nach Reasoning, das für einen solchen Anbieter wegfällt, gehen ohne ihre Ids: Bewahrt er Antworten auf, kennt er sie und kann sie ohne das Reasoning davor ablehnen. Zwei Arten von Anbietern kommen ohne Siegel aus, ihre Streams gehen daher unverändert durch:

- **Ein Anbieter mit `without_openai_encrypted_reasoning()`**, also jeder [lokale Server](../../console/model-servers.md) und Hetzner, schreibt nichts, was man für den Inhalt von OpenAI halten könnte. Sein eigener `encrypted_content` bleibt, wie er ist, etwa der Klartext von Ollama. Von einem Item, das ein anderer Anbieter verschlüsselt hat, bekommt er den Text oder die Zusammenfassung, als einen Teil von dessen `content` (`with_readable_reasoning()`). llama.cpp und Jan lehnen jedes Item ohne Text dort ab, auch ein unverschlüsseltes, etwa das von Ollama, das nur eine Zusammenfassung hat: Diese geht dorthin, und ein Item ohne beides fällt weg und wird in `kaeso-left-out` genannt (`reasoning_needs_text()`). vLLM lehnt jeden `encrypted_content` ab und bekommt daher jedes solche Item auf diese Weise (`without_encrypted_reasoning()`), ebenso Hetzner, das wie vLLM antwortet, sowie NVIDIA NIM und Docker Model Runner, hinter denen es laufen kann.
- **Ein eigener Anbieter ohne Server** kann OpenAI hinter einem Proxy sein und bekommt daher jedes Item so, wie es kam. Ist er es nicht, wählen Sie seinen Server.

### Thinking, das Claude ablehnt

Eine Anfrage an ein Claude-Modell lässt außerdem einen `thinking`-Block weg:

- ohne Signatur oder mit `signature: ""`, wie ihn die Grok Build TUI für den `reasoning_content` von DeepSeek sendet;
- dessen Signatur verschlüsseltes Reasoning von OpenAI ist, ein Fernet-Token, das mit `gAAAAA` beginnt;
- dessen Signatur nur aus hexadezimalen Ziffern und Bindestrichen besteht, etwa die zufälligen Ids von vLLM und die Hashes von MiniMax. Claude signiert mit Base64 aus mehreren Hundert Bytes.

Woher eine andere rohe Signatur stammt, kann Kaeso nicht erkennen. Sie geht daher so, wie sie ankam, und Claude lehnt sie womöglich mit 400 ab. Kaeso sendet die Anfrage nicht ohne sie erneut, da es eine abgelehnte Anfrage nie ein zweites Mal sendet ([Wiederholungen](../../api/errors.md#wiederholungen)).

Wie jedes Reasoning, das ein Ziel nicht zurückspielen kann, wird weggelassenes Thinking in `kaeso-left-out` nicht genannt. Eine lange Agent-Sitzung enthält Hunderte Thinking-Blöcke, zu viele für einen Header.
