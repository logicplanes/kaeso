---
title: Eine Anfrage lesen
description: Sehen Sie, was eine protokollierte Anfrage gesendet und erhalten hat, wohin Zeit und Kosten gingen und wie sie den Cache nutzte.
order: 7
---

Öffnen Sie eine Anfrage aus den **Anfrageprotokollen** eines Projekts, um zu sehen, was die App gesendet und zurückbekommen hat, wohin die Zeit ging und was sie gekostet hat. Inhalte zu lesen erfordert das Recht **Prompts und Ausgaben ansehen**.

## Anfrage öffnen

Wählen Sie eine Anfrage, um sie zu öffnen:

| Tab | Inhalt |
| --- | --- |
| Übersicht | Das Ergebnis, die Route mit dem Reasoning-Aufwand, den die Anfrage verlangte, wer sie gesendet hat, die Zeiten, der Stream und die Nutzung. Modell, Alias, Schlüssel und Absender öffnen ihr Blatt oder ihren Routen-Editor, wenn Sie ihn öffnen dürfen, und die Filtertaste daneben und neben dem Status zeigt nur die Anfragen mit diesem Wert, während die Anfrage offen bleibt |
| Anfrage | Was die App gesendet hat. **Als curl kopieren** kopiert einen `curl`-Befehl, der sie erneut sendet, mit Ihrem Schlüssel aus `KAESO_API_KEY`; er erscheint bei JSON-Anfragen, deren Inhalt und Medien ganz gespeichert wurden, nicht bei Uploads oder ElevenLabs-Aufrufen |
| Antwort | Was die App zurückbekommen hat |
| Rohdaten | Der Protokolleintrag, wie die Platform API ihn liefert |

![Eine geöffnete Anfrage neben dem Anfrageprotokoll, mit Dauer, Token und Kosten über Zeitverlauf und Route](images/request.webp "Eine geöffnete Anfrage: zuerst das Ergebnis, dann der Zeitverlauf und die Route.")

Ein Router, etwa `orcarouter/auto` oder `openrouter/auto`, wählt für jede Anfrage ein Modell. **Modell** zeigt dann den Router, den die App angefragt hat, und **Vom Router gewählt** das Modell, das geantwortet hat, sofern der Anbieter es nennt. Antwortet ein weiteres Modell, das die Anfrage selbst nennt, etwa eines aus ihrer `models`-Liste, zeigt **Modell** dieses und **Angefragt als** das gewünschte. **Vom Router gewählt** nennt auch ein Modell außerhalb des Projekts, das laut OrcaRouter stattdessen geantwortet hat. CSV-Exporte enthalten es als `chosen_model`.

**Im Playground öffnen** oben an einer Anfrage im Format Anthropic Messages, Chat Completions, Responses oder Gemini probiert sie im [Playground](playground.md) erneut aus. Es nutzt das Modell, das geantwortet hat, sowie System-Prompt, Temperatur, Top P, maximale Tokens und Reasoning-Einstellungen der Anfrage. Der Text ihrer letzten Nutzernachricht steht im Eingabefeld.

Einen dort noch nicht gesendeten Prompt ersetzt es erst, wenn Sie bestätigen, und einen System-Prompt mit mehr als 8.000 Zeichen lässt es mit einem Hinweis weg. Es braucht die Rechte, Anfrageinhalte zu lesen und den Playground zu nutzen. Bei einer Anfrage, deren Inhalt nicht protokolliert wurde, und bei einem Modell, das Sie im Playground nicht nutzen können, bleibt es ausgegraut, mit dem Grund.

### Zeiten

Die Zeiten trennen die Arbeit von Kaeso von der der App und des Anbieters. **Upload der Anfrage** ist die Zeit, die die App zum Senden des Bodys brauchte, vom Beginn des Lesens durch Kaeso, bis alles angekommen war. Sie wächst mit der Größe des Bodys und der Verbindung der App, nicht mit der Arbeit von Kaeso.

**Kaeso-Overhead** ist die eigene Zeit von Kaeso, bevor es den Anbieter aufrief, ohne den Upload: Schlüssel prüfen, dekodieren, übersetzen und Limits prüfen. Ist die Route eines Alias ausgewichen, fehlt darin die Zeit, die die gescheiterten Schritte auf ihre Anbieter gewartet haben; sie steht unter **Zuerst versucht**.

Bei einem Stream ist **Stream-Verarbeitung** die Zeit, in der Kaeso die Events des Anbieters für die App übersetzt hat, ohne die Wartezeiten auf beide Seiten. Eine Zeit unter einer Millisekunde steht in Mikrosekunden da, etwa 180 µs. Der CSV-Export enthält alle drei in Mikrosekunden, als `request_upload_us`, `overhead_us` und `stream_processing_us`.

### Fehler und Kosten

Eine fehlgeschlagene Anfrage zeigt ihre Fehlerart, etwa **Ratenlimit erreicht**, **Kontext zu lang**, **Zeitüberschreitung**, **Client getrennt** oder **Client liest nicht mehr**. Hat der Anbieter eine Meldung gesendet, zeigt sie auch diese. Ein abgebrochener Stream wird als Fehler protokolliert, mit dem Stand, den er erreicht hat.

Eine Medienanfrage zeigt, was sie gesendet und erzeugt hat, etwa die Bilder, die gesprochenen Zeichen oder die Länge des Audios oder Videos ([Medien in Anfragen und Antworten](log-retention.md#medien-in-anfragen-und-antworten)). Hat das Modell keinen Preis für das, was eine Anfrage erzeugt hat, etwa ein Videomodell ohne Preis pro Clip, zeigen ihre Kosten **Unbekannt**, nicht 0 $. Fehlt nur der Preis pro Websuche, sagt der Eintrag das, zeigt die Kosten der Token, etwa **Mindestens 0,02 $**, und führt alle, die Preise festlegen dürfen, zu diesem Preis. Bei Anthropic, Google und OpenAI, deren Antworten auch einen Satz nennen können, für den Kaeso keinen Preis hat, bleiben die Kosten **Unbekannt**, und der Eintrag nennt eine Websuche nur als Beispiel. Die Spalte `cost_known` des Exports sagt dasselbe. Ein Modell, dessen Preise auf 0 stehen, etwa ein kostenloses Modell, kostet bekannte 0 $.

Rechnet ein Anbieter Audio nach seiner Länge ab, meldet aber keine, liest Kaeso die Länge aus dem Header der Datei. Die Kosten sagen das dann, und `cost_basis` im Export ist `measured` ([Audio](../api/audio.md#kosten-und-logs)).

Eine Anfrage, die Kaeso vor dem Senden abgelehnt hat oder die ihr Anbieter mit einem Fehler beantwortet hat, kostet 0 $; ihr Log zeigt trotzdem, was sie angefragt hat. Eine Anfrage, die vorzeitig endete, kostet, was ihr Anbieter bis dahin getan hatte ([gescheiterte Streams und Verbindungsabbrüche](../concepts/request-flow.md#verbindungsabbrüche)), ob die App ging, der Anbieter abbrach, ein Timeout ablief oder jemand die Sitzung stoppte. Das gilt auch für eine Antwort, die eine Guardrail blockiert hat; eine Echtzeitsitzung kostet, was sie bis zu ihrem Ende gesprochen oder gehört hat.

`cost_basis` im Export sagt, worauf die Kosten beruhen:

- `none`: Nichts wurde abgerechnet. Das ist eine Anfrage, die abgelehnt oder mit einem Fehler beantwortet wurde, ein Treffer im Antwort-Cache oder der Start eines Jobs, der bei seinem Ende abgerechnet wird.
- `measured`: Kaeso hat die Länge aus dem Header der Datei gelesen.
- `estimated`: Kaeso hat die Tokens geschätzt, etwa nachdem die App gegangen oder der Stream abgebrochen war.
- `source`: Kaeso hat keinen passenden Preis. Es berechnet, was die Quelle einer beobachteten Anfrage oder der Anbieter eines Videojobs als Kosten genannt hat ([Videos](../api/videos.md)).
- `reported`: die Nutzung des Anbieters selbst.

Der Inspektor zeigt für `none` **Nicht abgerechnet**. Einträge, die protokolliert wurden, bevor Kaeso `none` und `estimated` schrieb, sagen `reported`.

Die **Kosten** des Eintrags sind auch, was die Antwort der App mitgeteilt hat: `cost` in ihrer letzten Nutzung und, wenn sie nicht gestreamt wurde, der Header `kaeso-cost` ([Kosten in Antworten](../api/replies.md#kosten-in-antworten)). Kosten, denen ein Teil ohne Preis fehlt, sind dort mit `cost_partial` markiert.

### Aliasse und Medien

Eine Anfrage an einen Alias zeigt den **Alias**. Ist seine Route ausgewichen, listet **Zuerst versucht** die Schritte, die vor dem antwortenden Modell scheiterten, jeden mit Status und Dauer. Es listet auch die, die übersprungen wurden, weil sie gerade gescheitert waren ([Alias-Routen](../concepts/alias-routes.md)). Der CSV-Export enthält sie als `alias` und `fallbacks`.

Jeder [Klassifizierungsschritt](../concepts/alias-routes.md#klassifizierung), den die Anfrage passierte, zeigt ein **Routen-Label**: das Label, das Entscheidungsmodell, wie sicher es war und wie lange die Anfrage wartete, oder warum die Anfrage **Sonst** nahm. **Entscheidungsanfrage öffnen** öffnet die Anfrage, die der Schritt sendete; ihre Quelle ist **Route**, und sie verweist zurück auf die Anfrage, die sie einordnete. Der CSV-Export enthält sie als `route_labels`, etwa `route=complex`, und `routed_for`.

Eine Bildanfrage zeigt **Bilder**: wie viele die App gesendet und der Anbieter erzeugt hat, mit Größe und Qualität. Der CSV-Export hat sie als `media_unit`, `media_input`, `media_output` und `media_detail`. Eine Sprachanfrage zeigt **Sprache**, die zu sprechenden Zeichen, und eine Transkription **Audio**, die Länge des transkribierten Audios, jeweils mit ihrem Format. Im CSV ist `media_unit` `character` oder `millisecond`.

Eine Rerank-Anfrage zeigt **Reranking**, die abgerechneten Abfragen; `media_unit` im CSV ist `query`, und `media_input` hält die Abfragen.

Ein Video wird zweimal geloggt: sein Start als `videos` oder `videos/remix` und sein Ende als `videos/completed`. Das Ende trägt die Kosten sowie die Tags, den Client, den Alias und die Modelllinie der startenden Anfrage, sodass Filter danach es finden. Beide zeigen **Video**, die Clips und ihre Länge, mit der Auflösung; `media_unit` im CSV ist `video`, und `media_output` hält die erzeugten Millisekunden. Eine Bildgenerierung von ElevenLabs wird ebenso zweimal geloggt: ihr Start als `flows/image` und ihr Ende als `flows/image/completed`, das die Kosten trägt.

Ein Versuch, der kurz fehlschlug und wiederholt wurde, sagt **erneut versucht**, auch bei einer Anfrage, die ein Modell nennt.

### Inhalte

Die Tabs **Anfrage** und **Antwort** erfordern das Recht **Prompts und Ausgaben ansehen**. Sie sagen Ihnen, wenn dieses Recht fehlt, wenn kein Inhalt protokolliert wurde oder wenn seine Aufbewahrung abgelaufen ist. Embedding-Vektoren speichert Kaeso nie.

Bei einer Entscheidung listet **Anfrage** jede Frage in der Reihenfolge, in der die App sie gestellt hat, mit ihren Anweisungen und dem, was Ja und Nein, jede Option oder jede Stufe bedeutet. **Antwort** zeigt jede Antwort unter ihrer Frage mit einem Wahrscheinlichkeitsbalken für jede Option oder Stufe und der Konfidenz. Sie kennzeichnet eine abgelehnte Frage. Eine Antwort, die in einem Format protokolliert wurde, das diese Konsole noch nicht lesen kann (etwa von einem neueren Gateway), erscheint so, wie sie gespeichert wurde.

## Prompt-Caching prüfen

Die Spalte **Token ein / aus · Cache** endet mit dem Anteil der Eingabe jeder Anfrage, der aus dem Prompt-Cache gelesen wurde, etwa `· 0 %`. Ein langer Prompt, der nie zwischengespeichert wird, kostet jedes Mal den vollen Eingabepreis.

Anthropic speichert nur die Teile eines Prompts zwischen, die eine Anfrage mit `cache_control` markiert, und für Apps, die die Formate von OpenAI nutzen, setzt Kaeso diese Markierungen selbst. Eine Anfrage im Format von Anthropic ohne Markierung, die nichts aus dem Cache gelesen und nichts in ihn geschrieben hat, zeigt ihren Anteil in einer Warnfarbe. Ihre **Nutzung** nennt **Kein Cache-Breakpoint**, so unterscheidet sich eine fehlende Markierung von einem Cache-Fehltreffer. Manche Anthropic-kompatiblen Anbieter cachen auch ohne Markierung; ihre Anfragen zeigen keine Warnung, sobald sie aus dem Cache lesen oder in ihn schreiben.

Die **Nutzung** einer Anfrage listet außerdem **Aus dem Cache** und, für das Format von Anthropic, wie viele **Cache-Breakpoints** Kaeso gesendet hat. Der CSV-Export enthält diese Zahl als `cache_breakpoints`.

In einem Projekt mit eingeschaltetem [Antwort-Cache](response-cache.md) nennt die **Nutzung** außerdem, was der **Antwort-Cache** getan hat: die Anfrage beantwortet, sie an den Anbieter gesendet oder sie übergangen. Der CSV-Export enthält das als `response_cache`.

## Nächste Schritte

- [Anfrageprotokolle](request-logs.md): Finden Sie eine Anfrage, beobachten Sie laufende und folgen Sie einer Coding-Sitzung.
- [Protokolle aufbewahren, exportieren und löschen](log-retention.md): Legen Sie fest, was wie lange bleibt, exportieren Sie Protokolle und löschen Sie sie.
- [Fehler](../api/errors.md): Schlagen Sie nach, was eine fehlgeschlagene Anfrage der App zurückgibt.
