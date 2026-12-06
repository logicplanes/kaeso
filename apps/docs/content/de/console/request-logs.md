---
title: Anfrageprotokolle
description: Finden Sie jede Anfrage eines Projekts, sehen Sie Gesendetes und Erhaltenes, exportieren Sie Protokolle und wählen Sie, was bleibt.
order: 6
---

Finden Sie jede Anfrage, die ein Projekt bedient hat, sehen Sie, was sie gekostet hat und warum sie fehlgeschlagen ist, und exportieren oder löschen Sie Protokolle. Kaeso protokolliert jede Modellanfrage: das Modell, den Anbieter, den Status, Token, Kosten, Zeiten, den Schlüssel und wer sie gesendet hat. Mit eingeschalteter Inhaltsprotokollierung speichert es auch, was die App gesendet und zurückbekommen hat, und eine Anfrage erscheint wenige Sekunden nach ihrem Ende.

> [!NOTE]
> Eine Installation kann mit ausgeschalteten Anfrageprotokollen laufen ([festlegen, wie Anfrageprotokolle gespeichert werden](../self-hosting/installation.md#festlegen-wie-anfrageprotokolle-gespeichert-werden)). Ihre Projekte haben dann keine Seite **Anfrageprotokolle**, und **Protokollierung** sagt, dass die Protokolle aus sind. Nutzung und Kosten werden gleich gezählt.

## Anfrage finden

Öffnen Sie die Seite **Anfrageprotokolle** eines Projekts. Sie listet Anfragen, die neuesten zuerst, aus der letzten Stunde, den letzten 24 Stunden, 7 Tagen oder 30 Tagen oder einem selbst gewählten Zeitraum.

- **Filter hinzufügen** grenzt die Liste nach Schlüssel, Mitglied, Modell, dem Modell- oder Aliasnamen, den die App sendete (auch einem, den es nicht mehr gibt), Anbieter, Alias, App- und Anbieterformat, Endpunkt, Status, Ergebnis (**Fehlgeschlagen** oder **Erfolgreich**), Fehlerart, Streaming, Quelle (die API, der Playground, die Aufrufe eines [Evals](evals.md) als **Eval** oder **Beobachtet**, die Anfragen, die [Quellen](../sources/index.md) gemeldet haben), **Gemeldet von** (eine Quelle), der Antwort des [Antwort-Caches](response-cache.md), einer Dauer ab **Langsamer als** und Kosten ab einem Betrag ein. **Zurückgefallen** behält die Anfragen, deren Alias-Route auf einen späteren Schritt zurückfiel. Eine Stunde unter **Langsamste Stunden** in der Übersicht öffnet die Anfragen dieses Tages, die mindestens so langsam waren wie das 95. Perzentil der Stunde. **Tag** behält die Anfragen, die eine App mit `kaeso-tags` markiert hat ([Model API](../api/model-api.md)), und bietet die Tags der angezeigten Anfragen an; ein Tag im Abschnitt **Gesendet von** einer Anfrage setzt ihn ebenfalls. **Fehlermeldung** behält die Anfragen, deren Fehlermeldung den eingegebenen Text enthält, gleich in welcher Schreibweise. **Client** behält die Anfragen einer Client-App, benannt nach dem Anfang des User-Agents, etwa Codex oder das OpenAI Python SDK; der Abschnitt **Gesendet von** einer Anfrage nennt ihren Client und seine Version. **Guardrail** behält die Anfragen, die eine [Guardrail](guardrails.md) durchließ, blockierte oder umschrieb; der Inspektor nennt das Urteil jeder Guardrail unter **Guardrails** und bei eingebauten Regeln, wie viele Werte jede Art fand. Eingebaute Regeln mit **Im Anfrageprotokoll maskieren** halten die gefundenen Werte aus der gespeicherten Anfrage und Antwort heraus ([eingebaute Regeln](guardrails.md#eingebaute-regeln)). **Prompt** behält die Anfragen, die aus einem der [Prompts](prompts.md) des Projekts gefüllt wurden, und **Prompt-Version** die einer seiner Versionen; der Abschnitt **Route** einer Anfrage nennt Prompt und Version und öffnet sie.
- Passt nichts, sagt die leere Liste das, und **Filter zurücksetzen** entfernt alle Filter auf einmal; der Zeitraum bleibt.
- **Format der App** und **Format des Anbieters** grenzen sie auf eine Route ein, etwa OpenAI Responses zu Anthropic Messages. Caching, Overhead und Fehler unterscheiden sich oft zwischen Routen.
- **Live** fügt neue Anfragen hinzu, sobald sie eintreffen, und zeigt die, die noch laufen ([laufende Anfragen beobachten](#laufende-anfragen-beobachten)). Wenn Sie nach unten gescrollt haben, nennt ein Button die Zahl der neuen.
- Die Anzeigeoptionen wählen die Spalten und die Dichte. Neben den anfangs gezeigten bieten sie die Anfrage-ID, den User-Agent, die Client-IP, den Alias, die Formate (das der App, und das des Anbieters nach einem Pfeil, wenn Kaeso übersetzt hat), die Antwort des Antwort-Caches, die Zahl der Ausweichschritte, die Anfrage-ID des Anbieters und die [Feedback-Bewertungen](#eine-anfrage-bewerten). Die Konsole merkt sich die Auswahl.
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

- Claude Code nennt seine Sitzung und seine Subagents in den Headern `x-claude-code-session-id` und `x-claude-code-agent-id` jeder Anfrage. Ist `CLAUDE_CODE_GATEWAY_HINT_HEADERS` auf `1` gesetzt, nennt es auch den Nutzer-Prompt und die Art jeder Anfrage ([Claude Code einrichten](../get-started/coding-tools.md#claude-code-einrichten)).
- [Quellen](../sources/index.md) melden die Sitzungen von Claude Code, Codex, Gemini CLI und Grok Build und die Nutzer-Prompts aller außer Codex.
- **Sitzung** behält die Anfragen einer Sitzung. Der Filter bietet die Sitzungen der angezeigten Anfragen an, und der Abschnitt **Sitzung** einer Anfrage setzt ihn ebenfalls. Ist eine Sitzung gewählt, grenzen **Nutzer-Prompt** und **Agent** sie weiter ein. **Anfrageart** behält die Hauptunterhaltung, Züge von Subagents, Workflows, Komprimierungen oder Nebenanfragen wie Titel.
- Ist eine Sitzung gewählt, zeigt eine Zusammenfassung über der Liste ihre Kosten, ihre Anfragen mit der Zahl der Prompts und Agents, von denen sie kamen, ihre Token mit dem Anteil der Eingabe aus dem Cache und wie lange sie lief, im Zeitraum. **Nach Prompt** legt ihre Nutzer-Prompts in der Reihenfolge, in der sie eingegeben wurden, auf eine gemeinsame Zeitachse, danach die Komprimierungen und Nebenanfragen ohne Prompt in einer blassen Zeile; **Nach Agent** zeigt ihren Hauptagenten mit jedem Subagent unter dem Agent, der ihn gestartet hat, jeden nur mit seinen eigenen Anfragen. Jede Zeile zeigt Anfragen, Token, einen Balken von der ersten Anfrage bis zum Ende der letzten, die Dauer, den Anteil an den Kosten und die Kosten, sodass ein langer oder teurer Prompt oder Subagent auffällt. Ein Klick auf einen Eintrag listet seine Anfragen; ein zweiter Klick listet wieder die ganze Sitzung.
- Kaeso speichert die IDs so, wie der Client sie gesendet hat. Einen Wert über 128 Zeichen oder mit anderem als druckbarem ASCII lässt es weg, und die Anfrage geht trotzdem durch.

Die Seite liest sie aus `logs/sessions`, das die Filter des Anfrageprotokolls annimmt. `group_by=client_session` in der Nutzungszeitleiste teilt die Ausgaben eines Projekts nach Sitzung auf ([Platform API](../api/platform-api.md#routen)). Der CSV-Export hat die Spalten `client_session`, `client_prompt`, `client_agent`, `client_parent_agent`, `client_agent_type` und `client_request_class`.

## Tool-Aufruf finden

**Tools** oben auf der Seite listet stattdessen die Aufrufe, die MCP-Clients über das MCP-Portal des Projekts gemacht haben: das Tool, ob es aufgerufen wurde, fehlschlug oder abgelehnt wurde, den Aufrufer, den Client und wie lange der Server brauchte. Ein abgelehnter Aufruf nennt den Grund, etwa ein ausgeschaltetes Tool, eines, das auf Prüfung wartet oder außerhalb des Zugriffs des Aufrufers liegt, oder eine Tool-Aufrufrate. Mit eingeschalteter Inhaltsprotokollierung behält ein Aufruf auch seine Argumente und seine Antwort, sichtbar nur mit dem Recht **Prompts und Ausgaben ansehen**.

Die Tool-Aufrufe, die eine Quelle gemeldet hat, etwa die Aufrufe von Claude Code an seine eigenen MCP-Server, stehen ebenfalls hier, mit dem Servernamen, den der Client nennt. Die Tool-Aufrufe haben dieselbe Werkzeugleiste: **Filter hinzufügen** grenzt sie nach Schlüssel, Mitglied, **Gemeldet von**, MCP-Server, Tool, Status und Fehlerart ein, **Live** fügt neue Aufrufe hinzu, sobald sie eintreffen, und **Tool-Aufruf per ID öffnen** findet einen einzelnen Aufruf. Der Wechsel zwischen **Modelle** und **Tools** behält den Zeitraum, die Filter beider Ansichten und **Live**.

## Anfrage lesen

Wählen Sie eine Anfrage, um sie zu öffnen:

| Tab | Inhalt |
| --- | --- |
| Übersicht | Das Ergebnis, die Route mit dem Reasoning-Aufwand, den die Anfrage verlangte, wer sie gesendet hat, die Zeiten, der Stream und die Nutzung. Modell, Alias, Schlüssel und Absender öffnen ihr Blatt oder ihren Routen-Editor, wenn Sie ihn öffnen dürfen, und die Filtertaste daneben und neben dem Status zeigt nur die Anfragen mit diesem Wert, während die Anfrage offen bleibt |
| Anfrage | Was die App gesendet hat. **Als curl kopieren** kopiert einen `curl`-Befehl, der sie erneut sendet, mit Ihrem Schlüssel aus `KAESO_API_KEY`; er erscheint bei JSON-Anfragen, deren Inhalt und Medien ganz gespeichert wurden, nicht bei Uploads oder ElevenLabs-Aufrufen |
| Antwort | Was die App zurückbekommen hat |
| Rohdaten | Der Protokolleintrag, wie die Platform API ihn liefert |

**Im Playground öffnen** oben an einer Anfrage im Format Anthropic Messages, Chat Completions, Responses oder Gemini probiert sie im [Playground](playground.md) erneut aus: mit dem Modell, das geantwortet hat, mit System-Prompt, Temperatur, Top P, maximalen Tokens und Reasoning-Einstellungen der Anfrage und dem Text ihrer letzten Nutzernachricht im Eingabefeld. Einen dort noch nicht gesendeten Prompt ersetzt es erst, wenn Sie bestätigen, und einen System-Prompt mit mehr als 8.000 Zeichen lässt es mit einem Hinweis weg. Es braucht die Rechte, Anfrageinhalte zu lesen und den Playground zu nutzen.

Die Zeiten trennen die Arbeit von Kaeso von der der App und des Anbieters. **Upload der Anfrage** ist die Zeit, die die App zum Senden des Bodys brauchte, vom Beginn des Lesens durch Kaeso, bis alles angekommen war; sie wächst mit der Größe des Bodys und der Verbindung der App, nicht mit der Arbeit von Kaeso. **Kaeso-Overhead** ist die eigene Zeit von Kaeso, bevor es den Anbieter aufrief, ohne den Upload: Schlüssel prüfen, dekodieren, übersetzen und Limits prüfen. Ist die Route eines Alias ausgewichen, fehlt darin die Zeit, die die gescheiterten Schritte auf ihre Anbieter gewartet haben; sie steht unter **Zuerst versucht**. Bei einem Stream ist **Stream-Verarbeitung** die Zeit, in der Kaeso die Events des Anbieters für die App übersetzt hat, ohne die Wartezeiten auf beide Seiten. Eine Zeit unter einer Millisekunde steht in Mikrosekunden da, etwa 180 µs. Der CSV-Export enthält alle drei in Mikrosekunden, als `request_upload_us`, `overhead_us` und `stream_processing_us`.

Eine fehlgeschlagene Anfrage zeigt ihre Fehlerart, etwa **Ratenlimit erreicht**, **Kontext zu lang**, **Zeitüberschreitung**, **Client getrennt** oder **Client liest nicht mehr**. Hat der Anbieter eine Meldung gesendet, zeigt sie auch diese. Ein abgebrochener Stream wird als Fehler protokolliert, mit dem Stand, den er erreicht hat.

Eine Medienanfrage zeigt, was sie gesendet und erzeugt hat, etwa die Bilder, die gesprochenen Zeichen oder die Länge des Audios oder Videos ([Medien in Anfragen und Antworten](#medien-in-anfragen-und-antworten)). Hat das Modell keinen Preis für das, was eine Anfrage erzeugt hat, etwa ein Videomodell ohne Preis pro Clip, zeigen ihre Kosten **Unbekannt**, nicht 0 $; die Spalte `cost_known` des Exports sagt dasselbe. Ein Modell, dessen Preise auf 0 stehen, etwa ein kostenloses Modell, kostet bekannte 0 $. Rechnet ein Anbieter Audio nach seiner Länge ab, meldet aber keine, liest Kaeso die Länge aus dem Header der Datei; die Kosten sagen das dann, und `cost_basis` im Export ist `measured` ([Audio](../api/audio.md#kosten-und-logs)). Eine Anfrage, die Kaeso vor dem Senden abgelehnt hat oder die ihr Anbieter abgelehnt hat oder an der er gescheitert ist, kostet 0 $ und zählt nicht zur Nutzung; ihr Log zeigt trotzdem, was sie angefragt hat. Eine App, die die Verbindung trennt, zahlt für das, was ihr Anbieter schon erhalten hat, und eine Echtzeitsitzung für das, was sie bis zu ihrem Ende gesprochen oder gehört hat. `cost_basis` im Export sagt, worauf die Kosten beruhen: `none`, wenn nichts abgerechnet wurde (eine abgelehnte oder gescheiterte Anfrage, ein Treffer im Antwort-Cache oder der Start eines Jobs, der bei seinem Ende abgerechnet wird), `measured`, `estimated`, wenn Kaeso die Tokens geschätzt hat, etwa nachdem die App gegangen war, oder `reported`, die Nutzung des Anbieters selbst. Der Inspektor zeigt für `none` **Nicht abgerechnet**. Einträge, die protokolliert wurden, bevor Kaeso `none` und `estimated` schrieb, sagen `reported`.

Die **Kosten** des Eintrags sind auch, was die Antwort der App mitgeteilt hat: `cost` in ihrer letzten Nutzung und, wenn sie nicht gestreamt wurde, der Header `kaeso-cost` ([Kosten in Antworten](../api/model-api.md#kosten-in-antworten)). Kosten, denen ein Teil ohne Preis fehlt, sind dort mit `cost_partial` markiert.

Eine Anfrage an einen Alias zeigt den **Alias**. Ist seine Route ausgewichen, listet **Zuerst versucht** die Schritte, die vor dem antwortenden Modell scheiterten, jeden mit Status und Dauer, und die, die übersprungen wurden, weil sie gerade gescheitert waren ([Alias-Routen](../concepts/alias-routes.md)). Der CSV-Export enthält sie als `alias` und `fallbacks`. Eine Bildanfrage zeigt **Bilder**: wie viele die App gesendet und der Anbieter erzeugt hat, mit Größe und Qualität; der CSV-Export hat sie als `media_unit`, `media_input`, `media_output` und `media_detail`. Eine Sprachanfrage zeigt **Sprache**, die zu sprechenden Zeichen, und eine Transkription **Audio**, die Länge des transkribierten Audios, jeweils mit ihrem Format; `media_unit` im CSV ist `character` oder `millisecond`. Ein Video wird zweimal geloggt: sein Start als `videos` oder `videos/remix` und sein Ende als `videos/completed`, das die Kosten sowie die Tags, den Client, den Alias und die Modelllinie der startenden Anfrage trägt, sodass Filter danach es finden. Beide zeigen **Video**, die Clips und ihre Länge, mit der Auflösung; `media_unit` im CSV ist `video`, und `media_output` hält die erzeugten Millisekunden. Eine Bildgenerierung von ElevenLabs wird ebenso zweimal geloggt: ihr Start als `flows/image` und ihr Ende als `flows/image/completed`, das die Kosten trägt. Ein Versuch, der kurz fehlschlug und wiederholt wurde, sagt **erneut versucht**, auch bei einer Anfrage, die ein Modell nennt.

Die Tabs **Anfrage** und **Antwort** erfordern das Recht **Prompts und Ausgaben ansehen**. Sie sagen Ihnen, wenn dieses Recht fehlt, wenn kein Inhalt protokolliert wurde oder wenn seine Aufbewahrung abgelaufen ist. Embedding-Vektoren speichert Kaeso nie. Bei einer Entscheidung listet **Anfrage** jede Frage in der Reihenfolge, in der die App sie gestellt hat, mit ihren Anweisungen und dem, was Ja und Nein, jede Option oder jede Stufe bedeutet; **Antwort** zeigt jede Antwort unter ihrer Frage mit einem Wahrscheinlichkeitsbalken für jede Option oder Stufe und der Konfidenz und kennzeichnet eine abgelehnte Frage. Eine Antwort, die in einem Format protokolliert wurde, das diese Konsole noch nicht lesen kann (etwa von einem neueren Gateway), erscheint so, wie sie gespeichert wurde.

## Medien in Anfragen und Antworten

Standardmäßig bewahren Anfrageprotokolle keine Medien auf. Ein Bild, ein Audioclip, ein Video oder eine Datei in einer Anfrage oder Antwort wird als Medientyp, Größe und, bei einem Bild, mit den Abmessungen protokolliert. Die Tabs zeigen es als Zeile wie **Bild (PNG, 1.024 × 768, 1,2 MB), nicht aufbewahrt**. Medien in den Argumenten oder der Antwort eines Tool-Aufrufs werden genauso protokolliert. In längerem Text, etwa Markdown oder der Antwort eines Tools, weicht eine `data:`-URL einem Hinweis wie `[kaeso_media: image/png, 1258291 bytes, not_kept]`. Ein Anfragekörper, der kein JSON ist oder tiefer als 128 Ebenen verschachtelt ist, wird als eine Datei protokolliert. Base64 zählt auch dann als Datei, wenn es in Zeilen umbrochen oder nicht ganz gültig ist.

Schalten Sie **Medien aufbewahren** ein, um diese Dateien mit den Inhalten aufzubewahren: unter **Organisationseinstellungen** › **Protokollierung** für die Organisation und in den **Einstellungen** eines Projekts für das Projekt. Beide müssen eingeschaltet sein, die Inhaltsprotokollierung ebenfalls. Kaeso bewahrt dann auf, was Apps inline senden oder hochladen, und die Bilder und Sprachausgaben, die Modelle zurückgeben.

Eine Anfrage bewahrt höchstens 10 MiB Medien auf, gezählt in der Reihenfolge der Dateien über Anfrage und Antwort hinweg. Eine Datei, die nicht mehr passt, erscheint als **zu groß zum Aufbewahren**. Eine gestreamte Bild- oder Sprachantwort wird genauso protokolliert wie eine, die im Ganzen ankommt. Kaeso bewahrt nie das Video auf, das ein Videomodell erzeugt und das die App in einer späteren Anfrage abruft, und nie das Audio einer Echtzeit-Sitzung.

Die Tabs **Anfrage** und **Antwort** zeigen ein aufbewahrtes Bild als Miniatur, die sich größer öffnet, spielen aufbewahrtes Audio und Video ab und bieten jede Datei zum Herunterladen an. Die Konsole zeichnet oder spielt nur Dateien, deren Bytes ein PNG-, JPEG-, GIF-, WebP- oder AVIF-Bild oder MP3-, WAV-, Ogg-, FLAC-, MP4- oder WebM-Audio oder -Video sind. Alles andere, etwa ein SVG, eine HTML-Seite oder ein PDF, lässt sich nur herunterladen. Medien im Web erscheinen als Link, und die Konsole ruft sie nie ab.

Bei eingeschalteter Inhaltsprotokollierung protokolliert Kaeso den Text eines Transkripts und die Antwort einer Bild- oder Sprachanfrage, mit ihren Medien aufbewahrt oder ausgelassen wie oben.

Inhalte, die protokolliert wurden, bevor Kaeso Medien ausließ, behalten die Medien, mit denen sie gespeichert wurden, bis ihre Inhaltsaufbewahrung endet. Um sie früher zu entfernen, verkürzen Sie die Aufbewahrung für **Inhalte** oder [löschen Sie die Protokolle](#protokolle-löschen) dieser Tage.

Aufbewahrte Medien zählen zum Platz unter **Speicher**, werden mit den Inhalten gelöscht, wenn deren Aufbewahrung endet, und gehören zu einem Export mit Inhalten.

## Prompt-Caching prüfen

Die Spalte **Token ein / aus · Cache** endet mit dem Anteil der Eingabe jeder Anfrage, der aus dem Prompt-Cache gelesen wurde, etwa `· 0 %`. Ein langer Prompt, der nie zwischengespeichert wird, kostet jedes Mal den vollen Eingabepreis.

Anthropic speichert nur die Teile eines Prompts zwischen, die eine Anfrage mit `cache_control` markiert, und für Apps, die die Formate von OpenAI nutzen, setzt Kaeso diese Markierungen selbst. Eine Anfrage im Format von Anthropic ohne Markierung, die nichts aus dem Cache gelesen und nichts in ihn geschrieben hat, zeigt ihren Anteil in einer Warnfarbe. Ihre **Nutzung** nennt **Kein Cache-Breakpoint**, so unterscheidet sich eine fehlende Markierung von einem Cache-Fehltreffer. Manche Anthropic-kompatiblen Anbieter cachen auch ohne Markierung; ihre Anfragen zeigen keine Warnung, sobald sie aus dem Cache lesen oder in ihn schreiben.

Die **Nutzung** einer Anfrage listet außerdem **Aus dem Cache** und, für das Format von Anthropic, wie viele **Cache-Breakpoints** Kaeso gesendet hat. Der CSV-Export enthält diese Zahl als `cache_breakpoints`.

In einem Projekt mit eingeschaltetem [Antwort-Cache](response-cache.md) nennt die **Nutzung** außerdem, was der **Antwort-Cache** getan hat: die Anfrage beantwortet, sie an den Anbieter gesendet oder sie übergangen. Der CSV-Export enthält das als `response_cache`.

## Eine Anfrage bewerten

Die **Übersicht** einer Anfrage listet unter **Feedback** ihre Feedback-Bewertungen auf. Jede zeigt ihren Namen und Wert, ihren Kommentar und wer sie wann gesetzt hat: den Schlüssel, mit dem eine App sie gesendet hat, oder ein Mitglied oder Dienstkonto. Eine Bewertung `true` oder `false` steht als **Ja** oder **Nein** da. Apps senden Bewertungen mit [`POST /v1/feedback`](../api/model-api.md#feedback-bewertungen). Kommentare erscheinen nur mit dem Recht **Prompts und Ausgaben ansehen**.

1. Öffnen Sie die Anfrage und wählen Sie **Anfrage bewerten**.
2. Behalten Sie den Namen `score` oder geben Sie einen anderen ein.
3. Wählen Sie **Ja**, **Nein** oder **Zahl**, und geben Sie für eine Zahl einen Wert von 0 bis 1 ein. **Ja** zählt als 1 und **Nein** als 0.
4. Fügen Sie bei Bedarf einen Kommentar hinzu, und wählen Sie **Bewertung speichern**.

Eine Bewertung mit einem Namen, den die Anfrage schon hat, ersetzt diese Bewertung, und die Schaltfläche neben einer Bewertung entfernt sie. Beides erfordert das Recht **Anfragen bewerten**, und das Audit-Protokoll hält beides fest.

Die Anzeigeoptionen fügen eine Spalte **Feedback** hinzu, die die Bewertungen jeder Anfrage auflistet. Der Filter **Feedback** behält die Anfragen mit einer Bewertung dieses Namens. **Bewertung mindestens** und **Bewertung höchstens** behalten die Anfragen mit einer Bewertung in diesem Bereich; ist **Feedback** gesetzt, zählt nur die Bewertung dieses Namens. Auch Exporte enthalten die Bewertungen: in CSV eine Spalte `feedback` mit Paaren `name=score` wie `accuracy=0.8, helpful=1`, in JSON Lines eine Liste `feedback`.

Bewertungen werden mit ihrer Anfrage gelöscht, durch die [Aufbewahrung](#aufbewahrung) und beim [Löschen von Protokollen](#protokolle-löschen).

## Protokolle exportieren

**Exportieren** lädt die Anfragen herunter, die zu den aktuellen Filtern passen:

| Format | Enthält |
| --- | --- |
| CSV | Metadaten, für Tabellenkalkulationen. Die Kosten stehen in `cost_usd`, in einer Organisation mit anderer Währung auch in dieser, etwa `cost_eur` ([Währungen](../concepts/currencies.md)) |
| JSON Lines | Metadaten, eine Anfrage pro Zeile |
| JSON Lines mit Inhalt | Metadaten und die gespeicherten Anfragen und Antworten |

Exportieren erfordert das Recht **Protokolle exportieren**, mit Inhalt zusätzlich **Prompts und Ausgaben ansehen**.

**Zu Datensatz hinzufügen** kopiert die Anfragen, die zu den Filtern passen, höchstens die neuesten 1.000, in einen [Datensatz](datasets.md) für Evals; dieselbe Schaltfläche im Inspektor einer Anfrage kopiert diese Anfrage. Dafür ist das Recht **Protokollierte Anfragen zu Datensätzen hinzufügen** nötig.

Unter **Tools** lädt **Exportieren** die Tool-Aufrufe herunter, die zu den Filtern dort passen, in denselben drei Formaten; mit Inhalt trägt jeder Aufruf seine gespeicherten Argumente und sein Ergebnis. Die Datei heißt `kaeso-tool-calls-…`.

In CSV setzt Kaeso jeden Textwert in doppelte Anführungszeichen. Ein `'` setzt es vor jeden Wert, der mit `=`, `+`, `-`, `@`, einem Tabulator oder einem Wagenrücklauf beginnt. Dasselbe gilt für einen Wert mit `;`, `|` oder einem Tabulator und nach einem solchen Trennzeichen, wenn eines dieser Zeichen folgt. Eine Tabellenkalkulation zeigt den Wert dann als Text, statt ihn als Formel auszuführen, an welchem Trennzeichen sie auch teilt.

## Aufbewahrung

Jede Organisation legt unter **Organisationseinstellungen** › **Protokollierung** fest, was sie aufbewahrt und wie lange:

| Einstellung | Standard | Wirkung |
| --- | --- | --- |
| Anfrageinhalte protokollieren | An | Ob Anfragen und Antworten mit ihren Protokolleinträgen gespeichert werden |
| Medien aufbewahren | Aus | Ob protokollierte Inhalte ihre Bilder, Audios und Dateien behalten, bis 10 MiB je Anfrage |
| Aufbewahrung der Metadaten | 90 Tage | Wie lange Protokolleinträge bleiben |
| Aufbewahrung der Inhalte | 30 Tage | Wie lange Anfragen und Antworten bleiben. Nie länger als die Metadaten |

Eine kürzere Aufbewahrung löscht nach Ihrer Bestätigung sofort ältere Einträge, und die Einträge, die sie behält, laufen danach ebenfalls nach der kürzeren Aufbewahrung ab; eine längere gilt für neue. Die Installation legt die Standards für neue Organisationen fest und die längste Aufbewahrung, die eine Organisation wählen darf ([Instanzeinstellungen](instance-administration.md#installationseinstellungen-ändern)). Diese Einstellungen, die Inhaltsprotokollierung oder das Aufbewahren von Medien der Organisation zu ändern erfordert das Recht **Protokollierung verwalten** und eine kürzliche Anmeldung.

Ein Projekt kann die Inhaltsprotokollierung für sich in seinen **Einstellungen** ausschalten, mit dem Recht **Inhaltsprotokollierung schalten**. Eine App hält den Inhalt einer einzelnen Anfrage mit dem Header `kaeso-log-content: off` heraus ([Modell-API](../api/model-api.md#inhalt-aus-dem-protokoll-halten)). Einschalten kann es sie nicht, solange die Organisation sie ausgeschaltet hat. Dasselbe Recht schaltet **Medien aufbewahren** für das Projekt, was nicht geht, solange die Organisation keine Medien aufbewahrt.

## Protokolle löschen

Der Tab **Speicher** unter **Protokollierung** zeigt, wie viele Einträge die Organisation aufbewahrt und wie viel Platz sie je Projekt belegen. **Logische Größe** zählt den Inhalt jeder Anfrage so, wie er ankam; **Auf Datenträger** zählt eine lange Nachricht, die ein Gespräch in späteren Anfragen wiederholt, einmal, so wie Kaeso sie speichert, und jede Anfrage liest sich weiterhin genau so, wie sie gesendet wurde. Er und der Tab **Löschungen** erfordern das Recht **Protokollspeicher ansehen**.

1. Wählen Sie auf dem Tab **Löschungen** **Protokolle löschen**.
2. Wählen Sie ganze UTC-Tage und alle Projekte oder eines.
3. Geben Sie zur Bestätigung `delete` ein.

Kaeso löscht die Protokolle dieser Tage endgültig und behält Nutzung und Kosten. Die Liste zeigt jede Löschung als **In Warteschlange** oder **Erledigt**, und höchstens 10 Löschungen warten zugleich. Sie listet auch die Löschungen, die eine kürzere Aufbewahrung startet, als **Kürzere Aufbewahrung der Metadaten** oder **Kürzere Aufbewahrung der Inhalte**. Eine Löschung, die fehlgeschlagen ist und erneut laufen wird, zeigt „Neuer Versuch:“ und den Fehler. Löschen erfordert das Recht **Protokolle löschen** und eine kürzliche Anmeldung.

## Nächste Schritte

- [Organisationen und Projekte](organizations-and-projects.md): Schalten Sie die Inhaltsprotokollierung für ein einzelnes Projekt aus.
- [Fehler](../api/errors.md): Schlagen Sie nach, was eine fehlgeschlagene Anfrage der App zurückgibt.
- [Anforderungen](../self-hosting/requirements.md): Planen Sie den Speicherplatz, den Anfrageprotokolle belegen.
