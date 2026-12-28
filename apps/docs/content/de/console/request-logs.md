---
title: Anfrageprotokolle
description: Finden Sie jede Anfrage eines Projekts, beobachten Sie laufende, folgen Sie einer Coding-Sitzung und bewerten Sie Antworten.
order: 6
---

Finden Sie jede Anfrage, die ein Projekt bedient hat, sehen Sie, was sie gekostet hat und warum sie fehlgeschlagen ist, und exportieren oder löschen Sie Protokolle. Kaeso protokolliert jede Modellanfrage: das Modell, den Anbieter, den Status, Token, Kosten, Zeiten, den Schlüssel und wer sie gesendet hat. Mit eingeschalteter Inhaltsprotokollierung speichert es auch, was die App gesendet und zurückbekommen hat, und eine Anfrage erscheint wenige Sekunden nach ihrem Ende.

> [!NOTE]
> Eine Installation kann mit ausgeschalteten Anfrageprotokollen laufen ([festlegen, wie Anfrageprotokolle gespeichert werden](../self-hosting/installation.md#festlegen-wie-anfrageprotokolle-gespeichert-werden)). Ihre Projekte haben dann keine Seite **Anfrageprotokolle**, und **Protokollierung** sagt, dass die Protokolle aus sind. Nutzung und Kosten werden gleich gezählt.

## Anfrage finden

Öffnen Sie die Seite **Anfrageprotokolle** eines Projekts. Sie listet Anfragen, die neuesten zuerst, aus der letzten Stunde, den letzten 24 Stunden, 7 Tagen oder 30 Tagen oder einem selbst gewählten Zeitraum.

Mit dem Recht, die Nutzung zu sehen, zeigt ein Diagramm über der Liste, wann wie viele dieser Anfragen kamen. Wählen Sie die Zahl der fehlgeschlagenen, um nur diese aufzulisten. Das Diagramm ist ausgeblendet, wenn der Zeitraum länger als 62 Tage ist oder ein Filter gesetzt ist, nach dem es nicht zählen kann.

![Die Seite Anfrageprotokolle eines Projekts, ein Diagramm der Anfragen pro Tag über einer Tabelle mit Zeit, Status, Modell, Dauer und Token](images/request-logs.webp "Anfrageprotokolle: eine Zeile pro Anfrage, die neueste zuerst.")

- **Filter hinzufügen** grenzt die Liste nach Schlüssel, Mitglied, Modell, dem Modell- oder Aliasnamen, den die App sendete (auch einem, den es nicht mehr gibt), Anbieter, Alias, App- und Anbieterformat, Endpunkt, Status, Ergebnis (**Fehlgeschlagen** oder **Erfolgreich**), Fehlerart, Streaming, Quelle (die API, der Playground, die Aufrufe eines [Evals](evals.md) als **Eval**, **Beobachtet**, die Anfragen, die [Quellen](../sources/index.md) gemeldet haben, oder **Route**, die Entscheidungsanfragen, die der Klassifizierungsschritt einer Route sendete), **Gemeldet von** (eine Quelle), **Routen-Label** (das Label, das ein [Klassifizierungsschritt](../concepts/alias-routes.md#klassifizierung) vergab, oder **Sonst**), der Antwort des [Antwort-Caches](response-cache.md), einer Dauer ab **Langsamer als** und Kosten ab einem Betrag ein.
  - **Zurückgefallen** behält die Anfragen, deren Alias-Route auf einen späteren Schritt zurückfiel.
  - Eine Stunde unter **Langsamste Stunden** in der Übersicht öffnet die Anfragen dieses Tages, die mindestens so langsam waren wie das 95.
  - Perzentil der Stunde.
  - **Tag** behält die Anfragen, die eine App mit `kaeso-tags` markiert hat ([Model API](../api/model-api.md)), und bietet die Tags der angezeigten Anfragen an; ein Tag im Abschnitt **Gesendet von** einer Anfrage setzt ihn ebenfalls.
  - **Fehlermeldung** behält die Anfragen, deren Fehlermeldung den eingegebenen Text enthält, gleich in welcher Schreibweise.
  - **Client** behält die Anfragen einer Client-App, etwa Codex oder das OpenAI Python SDK, die des Zeitraums zuerst ([welche Clients Kaeso benennt](#sehen-welcher-client-eine-anfrage-gesendet-hat)).
  - **Guardrail** behält die Anfragen, die eine [Guardrail](guardrails.md) durchließ, blockierte oder umschrieb; der Inspektor nennt das Urteil jeder Guardrail unter **Guardrails** und bei eingebauten Regeln, wie viele Werte jede Art fand.
  - Eingebaute Regeln mit **Im Anfrageprotokoll maskieren** halten die gefundenen Werte aus der gespeicherten Anfrage und Antwort heraus ([eingebaute Regeln](guardrails.md#eingebaute-regeln)).
  - **Prompt** behält die Anfragen, die aus einem der [Prompts](prompts.md) des Projekts gefüllt wurden, und **Prompt-Version** die einer seiner Versionen; der Abschnitt **Route** einer Anfrage nennt Prompt und Version und öffnet sie.
- Passt nichts, sagt die leere Liste das, und **Filter zurücksetzen** entfernt alle Filter auf einmal; der Zeitraum bleibt.
- **Format der App** und **Format des Anbieters** grenzen sie auf eine Route ein, etwa OpenAI Responses zu Anthropic Messages. Caching, Overhead und Fehler unterscheiden sich oft zwischen Routen.
- **Live** fügt neue Anfragen hinzu, sobald sie eintreffen, und zeigt die, die noch laufen ([laufende Anfragen beobachten](#laufende-anfragen-beobachten)). Wenn Sie nach unten gescrollt haben, nennt ein Button die Zahl der neuen.
- Die Anzeigeoptionen wählen die Spalten und die Dichte. Neben den anfangs gezeigten bieten sie die Anfrage-ID, den User-Agent, die Client-IP, den Alias, die Formate (das der App, und das des Anbieters nach einem Pfeil, wenn Kaeso übersetzt hat), die Antwort des Antwort-Caches, die Zahl der Ausweichschritte, die Anfrage-ID des Anbieters und die [Feedback-Bewertungen](#eine-anfrage-bewerten). Die Konsole merkt sich die Auswahl; **Zurücksetzen** bringt die anfänglichen Spalten zurück.
- **Anfrage per ID öffnen** findet die Anfrage, deren Header `kaeso-request-id` Ihre App erhalten hat.

Eine Anfrage, die eine Quelle gemeldet hat, etwa eine, die Claude Code direkt an Anthropic gesendet hat, trägt die Markierung **Beobachtet** und nennt ihre Quelle, wo sonst ein Schlüssel stünde. Ihre Details sagen, dass Kaeso sie protokolliert und gezählt hat, sie aber nicht routen, begrenzen oder stoppen konnte ([Quellen](../concepts/sources.md)). Ihre Dauer zeigt einen Strich, wenn ihre Quelle keine Zeiten sendet.

Ist das Ergebnis auf **Fehlgeschlagen** gesetzt, zeigt **Häufigste Fehler** über der Liste die zehn häufigsten Fehler des Zeitraums: Anfragen mit derselben Fehlerart, demselben Status, Anbieter und derselben Meldung ohne ihre Zahlen und IDs, jeweils mit der Zahl der so fehlgeschlagenen Anfragen und der neuesten Meldung. Die Wahl eines Eintrags setzt diese Filter, die Meldung bis zu ihrer ersten Zahl oder ID.

Die Protokolle zu lesen erfordert das Recht **Anfrageprotokolle ansehen**.

## Laufende Anfragen beobachten

Mit **Live** erscheint eine Anfrage in dem Moment, in dem sie eintrifft, solange sie noch läuft. Ihre Zeile zeigt **Läuft**, wo ihr Status stehen wird, dazu, wie lange sie bisher läuft und was sie gerade tut: **Startet**, **Wartet auf den Anbieter**, **Streamt**, **Denkt nach**, **Schreibt einen Tool-Aufruf**, **Neuer Versuch** oder **Weicht aus**. Ein Stream zählt seine Ausgabe-Tokens, während sie eintreffen, mit den Tokens pro Sekunde; die Eingabe ist Kaesos Schätzung dessen, was es gesendet hat. Wenn die Anfrage endet, zeigt ihre Zeile Status und Dauer und füllt sich dann an derselben Stelle mit ihrem Protokolleintrag.

- Es gelten die Filter, auf die eine Anfrage schon vor ihrem Ende passt, etwa Schlüssel, Mitglied, Modell, Anbieter, Endpunkt, Tag und Sitzung. Filter darauf, wie eine Anfrage endete, etwa Status, Kosten oder Dauer, zeigen keine laufenden Anfragen.
- Wenn Sie eine laufende Anfrage wählen, öffnet sie sich mit Zeit, Ausgabe und Versuchen bis jetzt; der Rest erscheint, wenn sie endet.
- Die Seite zeigt die 100 neuesten laufenden Anfragen, auch die auf den anderen Gateways einer Installation, die mehrere betreibt. Sie hört auf zu beobachten, solange ihr Tab im Hintergrund liegt.
- Ein Screenreader hört höchstens alle zehn Sekunden, wie viele Anfragen laufen.

Die Seite liest sie aus `logs/running`, einem Stream von Server-Sent Events ohne Inhalte ([Platform API](../api/platform-api.md#routen)).

## Einer Sitzung folgen

Ein Coding-Tool wie Claude Code sendet in einer Sitzung Dutzende Anfragen: Züge der Hauptunterhaltung, Züge von Subagents, Komprimierungen und Titel. Kaeso speichert die Sitzung, den Nutzer-Prompt und den Agenten, die jede Anfrage nennt, damit das Protokoll sie zusammen zeigt.

- Claude Code nennt seine Sitzung und seine Subagents in den Headern `x-claude-code-session-id` und `x-claude-code-agent-id` jeder Anfrage. Ist `CLAUDE_CODE_GATEWAY_HINT_HEADERS` auf `1` gesetzt, nennt es auch den Nutzer-Prompt und die Art jeder Anfrage ([Claude Code einrichten](../coding-agents/claude-code.md)).
- [Quellen](../sources/index.md) melden die Sitzungen von Claude Code, Codex, Gemini CLI und Grok Build und die Nutzer-Prompts aller außer Codex.
- Codex nennt seine Sitzung in `session-id`, den Thread jedes Subagents in `thread-id` und den Zug des Nutzers, den Namen des Agents und die Art der Anfrage in `x-codex-turn-metadata`, sodass seine Züge als Nutzer-Prompts erscheinen.
- OpenCode nennt seine Sitzung in `x-opencode-session-id` und bei der Sitzung eines Subagents auch die, die ihn gestartet hat, in `x-opencode-parent-session-id`, sodass die Anfragen eines Subagents als Agent dieser Sitzung erscheinen. OpenCode nennt nur die Sitzung eine Ebene darüber, daher bilden die Anfragen der Subagents eines Subagents eine eigene Sitzung.
- Jedes andere Tool und jeder Agent kann `kaeso-session-id` senden, nach Belieben mit `kaeso-prompt-id`, `kaeso-agent-id`, `kaeso-parent-agent-id`, `kaeso-agent-type` und `kaeso-request-class`. Kaeso gibt diese Header nie an den Anbieter weiter.
- **Sitzung** behält die Anfragen einer Sitzung. Der Filter bietet die Sitzungen der angezeigten Anfragen an, und der Abschnitt **Sitzung** einer Anfrage setzt ihn ebenfalls. Ist eine Sitzung gewählt, grenzen **Nutzer-Prompt** und **Agent** sie weiter ein. **Anfrageart** behält die Hauptunterhaltung, Züge von Subagents, Workflows, Komprimierungen oder Nebenanfragen wie Titel.
- Ist eine Sitzung gewählt, nennt eine Zusammenfassung über der Liste das Coding-Tool, das sie gesendet hat, und zeigt ihre Kosten, ihre Anfragen mit der Zahl der Prompts und Agents, von denen sie kamen, ihre Token mit dem Anteil der Eingabe aus dem Cache und wie lange sie lief, im Zeitraum. **Nach Prompt** legt ihre Nutzer-Prompts in der Reihenfolge, in der sie eingegeben wurden, auf eine gemeinsame Zeitachse, danach die Komprimierungen und Nebenanfragen ohne Prompt als einen dünnen Balken; **Nach Agent** zeigt ihren Hauptagenten mit jedem Subagent unter dem Agent, der ihn gestartet hat, jeden nur mit seinen eigenen Anfragen. Jede Zeile zeigt Anfragen, Token, das Coding-Tool eines Agents, wenn die Sitzung mehr als eines hat, einen Balken von der ersten Anfrage bis zum Ende der letzten, die Dauer, den Anteil an den Kosten und die Kosten, sodass ein langer oder teurer Prompt oder Subagent auffällt. Ein Klick auf einen Eintrag listet seine Anfragen; ein zweiter Klick listet wieder die ganze Sitzung. **Hauptagent** und **Ohne Prompt** listen nichts auf.
- Die Zusammenfassung bietet allen, die Sitzungen stoppen dürfen, **Sitzung stoppen** an ([Sitzung stoppen](agent-protection.md#sitzung-stoppen)). Bei einer Sitzung, deren Anfragen alle eine Quelle meldet, sagt sie stattdessen, dass Kaeso die Sitzung sieht, ihre Anfragen aber nicht über Kaeso laufen und Kaeso sie daher nicht stoppen kann.
- Kaeso speichert die IDs so, wie der Client sie gesendet hat. Einen Wert über 128 Zeichen oder mit anderem als druckbarem ASCII lässt es weg, und die Anfrage geht trotzdem durch.

Die Seite liest sie aus `logs/sessions`, das die Filter des Anfrageprotokolls annimmt. `group_by=client_session` in der Nutzungszeitleiste teilt die Ausgaben eines Projekts nach Sitzung auf ([Platform API](../api/platform-api.md#routen)). Der CSV-Export hat die Spalten `client_session`, `client_prompt`, `client_agent`, `client_parent_agent`, `client_agent_type` und `client_request_class`.

## Sehen, welcher Client eine Anfrage gesendet hat

Kaeso benennt den Client hinter jeder Anfrage nach ihrem User-Agent, auch bei Anfragen, die protokolliert wurden, bevor es den Client kannte. Der Abschnitt **Gesendet von** einer Anfrage zeigt Name und Version des Clients und darunter den ganzen User-Agent zum Kopieren.

| Art | Clients mit eigenem Namen |
| --- | --- |
| Coding-Tools | Codex im Terminal, im Editor und als Desktop-App, Claude Code, Grok Build (früher Cursor) und sein TUI, GitHub Copilot, OpenCode, Gemini CLI, Antigravity, Qwen Code, Kimi Code CLI, Mistral Vibe, Kilo Code, Roo Code, Cline, Continue, Crush, goose, Zed, Pi, Letta Code und gptme |
| Assistenten, Automatisierung und Gateways | OpenClaw, Hermes Agent, Open WebUI, LobeHub, AnythingLLM, Jan, n8n, LiteLLM, Bifrost und ein anderes Kaeso-Gateway |
| Frameworks | AI SDK, OpenAI Agents SDK, Agent Development Kit, LangChain für Python, JavaScript und Java, Pydantic AI, DSPy, Mastra, Instructor, AutoGen, Semantic Kernel, Microsoft Agent Framework, Spring AI und Fantasy |
| SDKs | die von OpenAI und Anthropic für jede Sprache, Google Gen AI, Mistral, Cohere, Ollama und Hugging Face |
| HTTP-Bibliotheken und -Werkzeuge | curl, Wget, HTTPie, Hurl, Postman, Insomnia, Bruno, Grafana k6, Node.js, Bun, Deno und die gängigen Bibliotheken für Python, JavaScript, Go, Java, Ruby und PHP |
| Browser | Chrome, Safari, Firefox und Edge |

- Eine App zählt vor dem SDK, mit dem sie gebaut ist, und ein SDK vor seiner HTTP-Bibliothek: `Kilo-Code/7.8.32 ai-sdk/provider-utils/4.0.33` ist Kilo Code. Die Version ist die, die bei diesem Namen steht.
- Jeder andere Client zeigt den Namen und die Version, mit denen sein User-Agent beginnt, etwa **MyApp 1.2** für `MyApp/1.2`, in der Anfrage, unter den laufenden Anfragen und in seiner Sitzung. Der Filter **Client** und die Analysen zählen sie zusammen als **Anderer Client**. Geben Sie Ihrer eigenen App einen solchen User-Agent, und ihre Anfragen sagen, wer sie gesendet hat.
- **Kaeso** steht für die Anfragen, die Kaeso selbst sendet, etwa die eines Evals, und für seine eigenen Apps.
- Eine Anfrage, deren App keinen User-Agent gesendet hat, zeigt keinen Client; die Analysen führen sie unter **Kein User-Agent**.
- Eine Anfrage, die eine [Quelle](../sources/index.md) gemeldet hat, bekommt denselben Namen wie eine, die durch Kaeso ging.

Ein User-Agent ist, was die App über sich selbst sagt, und jede App kann jeden Text senden: Entscheiden Sie über [Schlüssel](api-keys.md) und Mitglieder, wer was darf, nie über den Client.

## Repository und Branch sehen

Kaeso speichert zu jeder Anfrage eines Coding-Tools das Repository und den Branch, in denen es arbeitet, damit Protokoll, Sitzung und Analysen zeigen, für welche Arbeit die Anfragen waren.

- `kaeso setup` richtet Claude Code und OpenCode 1 so ein, dass sie beide senden, gelesen aus dem Git-Checkout, in dem das Tool läuft: Claude Code fragt alle fünf Minuten, sodass der Branch `git checkout` folgt, OpenCode 1 höchstens einmal pro Minute; OpenCode 2 lädt sein Plugin nicht ([Coding-Tools anbinden](../cli/setup.md)).
- Codex nennt das Repository in seinen Zug-Metadaten über sein Remote `origin`, aber keinen Branch.
- Jedes Tool und jeder Agent kann sie in den Headern `kaeso-repository` und `kaeso-branch` senden, die Vorrang vor den Angaben von Codex haben. Kaeso gibt sie nie an den Anbieter weiter.
- Kaeso speichert ein Repository als Host und Pfad seines Remotes, etwa `git.example.com/acme/shop`, ohne Nutzernamen, Passwort, Token, Port, Query oder `.git`. Von einem lokalen Pfad behält es nur den Namen des letzten Ordners, sodass kein Pfad auf dem Rechner eines Entwicklers gespeichert wird. Es lässt ein Repository mit einem `@` außerhalb seiner Zugangsdaten aus, wo es ein Token enthalten könnte, einen Branch mit mehr als 200 Zeichen oder einem `:`, und beides mit einem Zeilenumbruch oder mit Zeichen, die Text verbergen oder umordnen; die Anfrage geht trotzdem durch.
- **Repository** und **Branch** unter **Filter hinzufügen** behalten die Anfragen eines Repositorys oder Branches. Der Abschnitt **Gesendet von** einer Anfrage nennt beide, und die Zusammenfassung einer Sitzung nennt, wo sie gearbeitet hat.
- In den Analysen teilen **Nach Repository** und **Nach Branch** die Nutzung eines Projekts für Zeiträume bis 62 Tage auf, und eine Zeile öffnet ihre Anfragen.

Die Nutzungszeitleiste nimmt `group_by=repository` und `group_by=branch`, das Anfrageprotokoll die Filter `repository` und `branch`, und der CSV-Export hat die Spalten `repository` und `branch`.

## Tool-Aufruf finden

**Tools** oben auf der Seite listet stattdessen die Aufrufe, die MCP-Clients über das MCP-Portal des Projekts gemacht haben: das Tool, ob es aufgerufen wurde, fehlschlug oder abgelehnt wurde, den Aufrufer, den Client und wie lange der Server brauchte. Ein abgelehnter Aufruf nennt den Grund, etwa ein ausgeschaltetes Tool, eines, das auf Prüfung wartet oder außerhalb des Zugriffs des Aufrufers liegt, oder eine Tool-Aufrufrate. Mit eingeschalteter Inhaltsprotokollierung behält ein Aufruf auch seine Argumente und seine Antwort, sichtbar nur mit dem Recht **Prompts und Ausgaben ansehen**.

Die Tool-Aufrufe, die eine Quelle gemeldet hat, etwa die Aufrufe von Claude Code an seine eigenen MCP-Server, stehen ebenfalls hier, mit dem Servernamen, den der Client nennt. Die Tool-Aufrufe haben dieselbe Werkzeugleiste: **Filter hinzufügen** grenzt sie nach Schlüssel, Mitglied, **Gemeldet von**, MCP-Server, Tool, Status und Fehlerart ein, **Live** fügt neue Aufrufe hinzu, sobald sie eintreffen, und **Tool-Aufruf per ID öffnen** findet einen einzelnen Aufruf. Der Wechsel zwischen **Modelle** und **Tools** behält den Zeitraum, die Filter beider Ansichten und **Live**.

## Anfrage lesen

Wählen Sie eine Anfrage, um sie zu öffnen. Ihre **Übersicht** zeigt das Ergebnis, die Route, wer sie gesendet hat, die Zeiten und die Nutzung, und **Anfrage** und **Antwort** zeigen, was die App gesendet und zurückbekommen hat. [Eine Anfrage lesen](read-a-request.md) erklärt jeden Teil, von Zeiten und Kosten bis zu Medien und Prompt-Caching.

## Eine Anfrage bewerten

Die **Übersicht** einer Anfrage listet unter **Feedback** ihre Feedback-Bewertungen auf. Jede zeigt ihren Namen und Wert, ihren Kommentar und wer sie wann gesetzt hat: den Schlüssel, mit dem eine App sie gesendet hat, oder ein Mitglied oder Dienstkonto. Eine Bewertung `true` oder `false` steht als **Ja** oder **Nein** da. Apps senden Bewertungen mit [`POST /v1/feedback`](../api/replies.md#feedback-bewertungen). Kommentare erscheinen nur mit dem Recht **Prompts und Ausgaben ansehen**.

1. Öffnen Sie die Anfrage und wählen Sie **Anfrage bewerten**.
2. Behalten Sie den Namen `score` oder geben Sie einen anderen ein.
3. Wählen Sie **Ja**, **Nein** oder **Zahl**, und geben Sie für eine Zahl einen Wert von 0 bis 1 ein. **Ja** zählt als 1 und **Nein** als 0.
4. Fügen Sie bei Bedarf einen Kommentar hinzu, und wählen Sie **Bewertung speichern**.

Eine Bewertung mit einem Namen, den die Anfrage schon hat, ersetzt diese Bewertung, und die Schaltfläche neben einer Bewertung entfernt sie. Beides erfordert das Recht **Anfragen bewerten**, und das Audit-Protokoll hält beides fest.

Die Anzeigeoptionen fügen eine Spalte **Feedback** hinzu, die die Bewertungen jeder Anfrage auflistet. Der Filter **Feedback** behält die Anfragen mit einer Bewertung dieses Namens. **Bewertung mindestens** und **Bewertung höchstens** behalten die Anfragen mit einer Bewertung in diesem Bereich; ist **Feedback** gesetzt, zählt nur die Bewertung dieses Namens. Auch Exporte enthalten die Bewertungen: in CSV eine Spalte `feedback` mit Paaren `name=score` wie `accuracy=0.8, helpful=1`, in JSON Lines eine Liste `feedback`.

Bewertungen werden mit ihrer Anfrage gelöscht, durch die [Aufbewahrung](log-retention.md#aufbewahrung) und beim [Löschen von Protokollen](log-retention.md#protokolle-löschen).

## Protokolle aufbewahren, exportieren und löschen

**Exportieren** lädt die Anfragen herunter, die zu den aktuellen Filtern passen, als CSV oder JSON Lines; `price_source` und `price_id` sagen, wessen Preis jede Anfrage gekostet hat: den von KPMR (`kpmr`), die eigene Version des Projekts (`project`), die vom Anbieter gemeldete Abrechnung (`provider`) oder die von einer Quelle gemeldeten Kosten (`source`) ([Projektpreise](../concepts/currencies.md#projektpreise)). Jede Organisation legt unter **Einstellungen** › Ihre Organisation › **Protokollierung** fest, ob Inhalte und Medien aufbewahrt werden und wie lange. [Protokolle aufbewahren, exportieren und löschen](log-retention.md) behandelt Exporte, Aufbewahrung, aufbewahrte Medien und das Löschen von Protokollen.

## Nächste Schritte

- [Eine Anfrage lesen](read-a-request.md): Sehen Sie, was eine Anfrage gesendet und zurückbekommen hat, wohin ihre Zeit und ihre Kosten gingen und wie sie den Cache genutzt hat.
- [Protokolle aufbewahren, exportieren und löschen](log-retention.md): Legen Sie fest, was wie lange bleibt, exportieren Sie Protokolle und löschen Sie sie.
- [Fehler](../api/errors.md): Schlagen Sie nach, was eine fehlgeschlagene Anfrage der App zurückgibt.
