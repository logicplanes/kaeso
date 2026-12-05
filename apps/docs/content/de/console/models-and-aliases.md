---
title: Modelle und Aliasse
description: Wählen Sie die Modelle, die ein Projekt aufrufen darf, passen Sie ihre Werte an und geben Sie ihnen eigene Namen.
order: 2
---

Wählen Sie die Modelle, die die Schlüssel eines Projekts aufrufen dürfen, und geben Sie ihnen eigene Namen. Der Katalog des Projekts auf seiner Seite **Modelle** listet diese Modelle, und eine Anfrage nach jedem anderen lehnt Kaeso ab. Modelle, ihre Werte und Aliasse zu ändern erfordert das Recht **Modelle verwalten**.

## Modelle hinzufügen

Wählen Sie **Modelle hinzufügen**, wählen Sie dann in der durchsuchbaren Liste neben dem Suchfeld einen Anbieter und durchsuchen Sie seine Modelle. Die von Ihrer Organisation verbundenen Anbieter stehen zuerst. Der Dialog merkt sich den Anbieter, bis Sie die Konsole neu laden oder sich abmelden. Bevor Sie einen wählen, beginnt er beim ersten Anbieter, für den die Organisation einen Schlüssel hat. Hat die Organisation keinen [Anbieter-Schlüssel](provider-keys.md) für ihn, weist der Dialog darauf hin, dass Anfragen an seine Modelle fehlschlagen, bis jemand einen hinzufügt.

Der Dialog listet die Modelle, die neuesten zuerst, jedes mit seinem Kontextfenster sowie seinen Eingabe- und Ausgabepreisen. Ein Router, ein Modell, das für jede Anfrage ein anderes Modell wählt, etwa `standardcompute` von Standard Compute, steht an erster Stelle und ist mit **Router** markiert. Passen mehr als 50 Modelle, zeigt er die ersten 50 und sagt, wie viele passen, sodass Sie sie mit der Suche eingrenzen. Wählen Sie eines oder mehrere aus und fügen Sie sie hinzu. **Veraltete anzeigen** listet auch veraltete Modelle, und **Werte prüfen** zeigt die Werte eines Modells, bevor Sie es hinzufügen.

Jedes Modell bringt seine Preise, Limits und Fähigkeiten von [KPMR](../kpmr/index.md) mit, der Kaeso Provider & Model Registry. Zwei Abkürzungen decken den Rest ab:

- **Alle aktuellen OpenAI-Modelle hinzufügen**, ebenso für jeden anderen Anbieter, fügt jedes nicht veraltete Text- und Embeddings-Modell des Anbieters hinzu. Modelle, die schon im Katalog sind, überspringt es, und später erscheinende Modelle fügt es nicht hinzu. Der Dialog sagt, wie viele Modelle er hinzufügt, und warnt vor 50 oder mehr.
- **Eigenes Modell hinzufügen** fügt ein Modell per ID hinzu. Kennt KPMR es nicht, geben Sie Eingaben und Ausgaben, Limits, Preise und das API-Format an, mit dem Kaeso es aufruft. Eine ID darf nicht `.` oder `..` sein und keines davon zwischen Schrägstrichen enthalten, weil eine URL diesen Teil verwirft.

Für einen [eigenen Anbieter](custom-providers.md#seine-modelle-hinzufügen) Ihrer Organisation listet der Dialog stattdessen die Modell-IDs, die die Modellliste des Anbieters nennt. Er trägt die Limits und Fähigkeiten ein, die er findet, und Sie geben die Preise ein.

Die Installation hält die Daten von KPMR selbst aktuell, standardmäßig etwa stündlich, und Instanz-Admins sehen ihren Stand unter [System](instance-administration.md#system-prüfen). Ein Modell, das KPMR nicht mehr führt, bleibt mit seinen letzten bekannten Werten im Katalog und ist als **Nicht mehr gelistet** markiert. Ein Modell, das KPMR als veraltet kennzeichnet, ist als **Veraltet** markiert, und eines mit Abschaltdatum als **Abschaltung** mit dem Tag; der Tab **Läuft aus** zeigt, wer sie noch aufruft, und stellt auf ihre Nachfolger um ([Modell-Lebenszyklus](../concepts/model-lifecycle.md)).

## Ein Modell finden

Der Tab **Katalog** gruppiert die Modelle nach Anbieter. Grenzen Sie ihn auf einen Anbieter ein, auf eine Fähigkeit wie **Tool-Aufrufe** oder **Bildeingabe**, nach **Status** auf die Modelle, die der Anbieter nicht bereitstellt (**Nicht verfügbar**) oder die KPMR als veraltet markiert oder nicht mehr listet, oder mit **Nur angepasste** auf Modelle, deren Werte in diesem Projekt geändert sind. Findet **Verfügbarkeit prüfen** nicht verfügbare Modelle, listet **Anzeigen** in seiner Meldung sie auf. Auf einem Smartphone liegen diese Filter unter **Filter**. Das Sortiermenü ordnet die Modelle jedes Anbieters nach **Modell-ID**, **Eingabepreis** oder **Neueste zuerst**.

## Verfügbarkeit

Nicht jedes Modell im Katalog stellt der Anbieter dem Anbieter-Schlüssel des Projekts auch bereit. Der Anbieter hat es vielleicht eingestellt, oder dem Schlüssel fehlt der Zugriff. Die Liste markiert solche Modelle als **Nicht verfügbar**, und das Sheet jedes Modells zeigt seine **Verfügbarkeit**:

| Verfügbarkeit | Bedeutung |
| --- | --- |
| Verfügbar | Der Anbieter hat es bei der letzten Prüfung oder Anfrage bereitgestellt |
| Nicht verfügbar | Der Anbieter hat erklärt, dass er es diesem Schlüssel nicht bereitstellt |
| Nicht geprüft | Noch liegt keine Antwort vor, oder ein Anbieter-Schlüssel der Organisation hat sich seither geändert |

Wählen Sie **Verfügbarkeit prüfen**, um den Anbieter jedes Modells mit dem Anbieter-Schlüssel des Projekts zu fragen. Kaeso markiert ein Modell nur dann als nicht verfügbar, wenn der Anbieter mit „nicht gefunden“ antwortet und seine Modellliste bestätigt, dass das Modell fehlt. Ein Transkriptionsmodell, das in der Liste fehlt, bleibt, wie es war, da manche Anbieter, etwa SpaceX, keine Transkriptionsmodelle auflisten. Kann Kaeso ein Modell nicht prüfen, behält das Modell seine Verfügbarkeit, und die Meldung nennt den Grund. Zum Beispiel hat das Projekt keinen Schlüssel für diesen Anbieter, oder der Anbieter hat den Schlüssel abgelehnt, auch wenn nur seine Modellliste ihn ablehnt.

Auch Anfragen ändern die Verfügbarkeit. Antwortet der Anbieter auf eine Anfrage mit „nicht gefunden“ und bestätigt seine Modellliste das, wird das Modell nicht verfügbar, und die App erhält einen [Fehler, der das sagt](../api/errors.md). Gelingt eine Anfrage nach einem nicht verfügbaren Modell, wird es wieder verfügbar. Jede Antwort zählt nur für den Anbieter-Schlüssel, der sie erhalten hat.

Ein nicht verfügbares Modell bleibt im Katalog, und Kaeso beantwortet Anfragen danach mit diesem Fehler, ohne den Anbieter aufzurufen. Anfragen gehen nie an ein anderes Modell. Die Modellliste der Modell-API (`GET /v1/models`) lässt es aus.

Um das zu beheben, geben Sie dem Anbieter-Schlüssel Zugriff auf das Modell, oder entfernen Sie das Modell aus dem Katalog. Alle fünf Minuten lässt Kaeso eine Anfrage zum Anbieter durch, um erneut zu fragen. Hat der Schlüssel Zugriff erhalten, wird das Modell von selbst wieder verfügbar, oder sofort, wenn Sie **Verfügbarkeit prüfen** wählen. Das Audit-Log verzeichnet jede Prüfung.

## Werte eines Modells ändern

Das Sheet eines Modells zeigt unter **Verwendete Werte** jeden Wert mit seiner Herkunft: von KPMR oder aus einem eigenen Wert dieses Projekts. **Werte anpassen** ändert sie nur für dieses Projekt, und **Auf KPMR zurücksetzen** stellt einen Wert der Quelle wieder her. Hat jemand anderes das Modell geändert, nachdem sein Sheet geladen wurde, meldet das Speichern dies und lädt die aktuellen Werte, sodass Sie Ihre Änderung erneut vornehmen können. **Im Playground ausprobieren** im Sheet eines Modells, das der Playground aufrufen kann, öffnet den [Playground](playground.md) mit diesem Modell. Seine Aliasse öffnen ihren Routen-Editor, und **Anfragen ansehen** und **Verlauf** öffnen die Anfragen an das Modell und seine Audit-Ereignisse.

| Wert | Bedeutung |
| --- | --- |
| Anzeigename | Der Name, den die Konsole zeigt |
| Eingaben, Ausgaben | Eingaben: Text, Bilder, PDF, Audio und Video. Ausgaben: Text, Bilder, Audio und Embeddings |
| Kontext, Ausgabelimit | Die Token-Limits des Modells. Ein eigenes Embedding-Modell hat kein Ausgabelimit ([eigene Anbieter](custom-providers.md#ein-embedding-modell-hinzufügen)) |
| Eingabe-, Ausgabe-, Cache-Lese-, Cache-Schreib- und Ein-Stunden-Cache-Schreibpreis | Je Million Token, in der Währung der Organisation oder einer anderen unter **Währung** gewählten, die Kaeso zum neuesten EZB-Kurs in US-Dollar berechnet ([Währungen](../concepts/currencies.md#preise)). Nutzung und Budgets rechnen mit den Preisen, die zum Zeitpunkt der Anfrage gelten. Der Cache-Schreibpreis ist der für fünf Minuten. Schreibzugriffe in Anthropics Ein-Stunden-Cache kosten den Ein-Stunden-Cache-Schreibpreis, den KPMR setzt, wo der Anbieter einen dokumentiert, etwa das Doppelte des Eingabepreises bei Anthropics Modellen. Ohne ihn, oder wenn Sie den Eingabepreis anpassen, kosten sie das Doppelte des Eingabepreises |
| Preise für lange Prompts | Die Preise, die KPMR für lange Prompts listet, etwa **Über 272K: 20,00 $ / 75,00 $** für Eingabe und Ausgabe. Ist der Prompt einer Anfrage samt gecachter Token länger als so viele Token, kosten alle Token der Anfrage samt Ausgabe diese Preise, in Nutzung und Budgets. Ein Preis, den eine Stufe offenlässt, ist der des Modells. Passen Sie den Eingabe-, Ausgabe-, Cache-Lese- oder Cache-Schreibpreis an, gelten die Preise von KPMR für lange Prompts nicht mehr, sodass Ihr Preis für jeden Prompt gilt |
| Preise für Audioeingabe und Audioausgabe | Die Preise, die KPMR für Audio-Token listet, etwa für die Audioeingabe eines Transkriptionsmodells. |
| Preise für Bildeingabe, Bildausgabe und gecachte Bildeingabe; Preise pro Einheit | Die Preise, die KPMR für Bild-Token und pro Bild, Megapixel, Zeichen, Sekunde, Minute, Stunde oder Video listet, etwa **$0.04 pro Bild der Ausgabe (low, 1K)**, **$0.143 pro Video der Ausgabe (720p, 5 s lang)** oder **$0.392 pro Sekunde der Ausgabe (pro, mit Ton, mit Stimmensteuerung)**. Ein Preis kann einen Modus, einen Stil, Stimmen, ein Eingabevideo, eine Pixelgrenze oder Clips über einer Länge nennen, und manche zählen Video-Token oder die Sekunden einer Echtzeitsitzung. Bild-Token, die ein Anbieter meldet, kosten die Bildpreise, und Bilder kosten die Preise pro Einheit, in Nutzung und Budgets gleichermaßen; ein Preis, den der Anbieter nur als Schätzung veröffentlicht, ist so gekennzeichnet. Ein Override eines Token-Preises ohne sie schaltet die von KPMR ab. Ein eigenes Bildmodell, dessen Ausgaben Bilder und kein Text sind, braucht seine Eingaben, Ausgaben und einen Preis pro Einheit oder einen Ausgabepreis |
| Sendet als | Das API-Format, mit dem Kaeso das Modell aufruft: Anthropic Messages, OpenAI Chat Completions, OpenAI Responses, OpenAI Embeddings, Gemini API, Gemini Embeddings oder ElevenLabs. Bei Gemini Enterprise Agent Platform beginnt ein neues eigenes Modell mit dem Format seiner Familie ([Hinweise zu Anbietern](../concepts/provider-notes.md)). Bleibt der Wert leer, geht eine Anfrage in einem Format, in dem der Anbieter das Modell nativ bedient, etwa die Anfrage einer Anthropic-App an DeepSeek, in diesem Format so, wie sie kam ([unterstützte Anbieter](../concepts/supported-providers.md#spalten)) |
| Tool-Aufrufe, Reasoning, strukturierte Ausgabe | Was das Modell unterstützt |
| Temperatur | Ob das Modell `temperature` annimmt |
| Erzwungene Tool-Wahl | Ob das Modell `tool_choice` mit `required`, `any` oder einem benannten Tool annimmt. Für ein Modell ohne diese Fähigkeit lehnt Kaeso solche Anfragen ab, bevor es den Anbieter aufruft |
| Adaptives Denken, Aufwandsstufen | Wie das Reasoning des Modells eingeschaltet wird und welche Stufen es annimmt |
| Thinking-Bindung | Ob ein Anthropic-Modell prüft, dass zurückgespieltes Denken aus derselben Unterhaltung stammt. Bei einem solchen Modell bittet Kaeso Anthropic, Denken zu verwerfen, das Apps in anderen Formaten verändert zurückschicken, statt die Anfrage scheitern zu lassen |
| Zeitlimit | Wie viele Sekunden eine Anfrage an dieses Modell dauern darf. Ohne Angabe gilt das Anfrage-Zeitlimit der Installation |
| Modell-ID beim Anbieter | Die ID, die Kaeso dem Anbieter statt der ID des Modells sendet, etwa den Namen eines Azure-Deployments, wenn er nicht die ID des Modells ist. Logs und Nutzung behalten die ID des Modells. Ohne Angabe wird die ID des Modells gesendet |
| Veröffentlicht | Das Veröffentlichungsdatum des Modells |

## Entscheidungsmodelle

Ein Entscheidungsmodell beantwortet typisierte Fragen an `/v1/decisions`, `/v1/systemone` und `/v1beta/decisions` ([Decisions-API](../api/decisions.md)). Der Dialog zum Hinzufügen kennzeichnet solche Modelle mit **Entscheidungen**, und das Hinzufügen jedes aktuellen Modells lässt Modelle aus, die nur Entscheidungen treffen; fügen Sie diese einzeln hinzu. Das Blatt eines Modells nennt unter **Entscheidungen**, ob es nur Entscheidungen trifft, welche Fragetypen es beantwortet und seine Limits. Wählen Sie für ein eigenes Modell bei einem Anbieter mit Decisions-API unter **Ausgaben** die Option **Entscheidungen**; dann braucht es nur seine Eingaben und seinen Eingabepreis. Auch der [Playground](playground.md#entscheidungsmodelle-befragen) stellt ihnen typisierte Fragen.

## Modelllinien

Eine Modelllinie ist ein Name wie `claude-opus-latest`, den [KPMR](../kpmr/index.md) auf das neueste stabile Modell einer Familie eines Anbieters zeigen lässt. Fügen Sie eine hinzu, und Apps, die sie aufrufen, erhalten das neueste Modell, ohne dass jemand einen Alias ändert.

Wählen Sie in **Modelle hinzufügen** unter den Suchergebnissen **Eine …-Modelllinie hinzufügen**: Die Liste zeigt jede Linie des Anbieters mit dem Modell, auf das sie jetzt zeigt. Wählen Sie, wie das Projekt ihr folgt, dann **Linie hinzufügen**. Die Linie erscheint im Katalog als `anthropic/claude-opus-latest`, markiert als **Linie** mit ihrem Modell, und Apps, Aliasse, Modellzugriff und Limits nutzen sie wie jedes Modell; ein Limit, das sie nennt, zählt jedes Modell, das sie erreicht. Ihre Werte sind die des Modells, auf das sie zeigt.

| Richtlinie | Wenn KPMR die Linie wechselt |
| --- | --- |
| Automatisch folgen | Die Linie wechselt innerhalb einer Stunde. Standard |
| Zuerst fragen | Die Linie wartet, und Mitglieder mit `models.manage` erhalten eine Benachrichtigung. **Wechseln** wechselt sie, **Behalten** bleibt und fragt erst bei einem neueren Modell wieder |
| Verzögern | Die Linie wechselt 1 bis 30 Tage nach KPMR, sodass sich ein Modell nach seinem Start einspielen kann. **Wechseln** wechselt sie früher |
| Festlegen | Die Linie bleibt, bis Sie eine andere Richtlinie wählen |

Eine Linie wechselt nie zu einem Modell, das sie nicht aufrufen kann: Fehlt dem Projekt der Anbieter-Schlüssel, oder darf ein Schlüssel, Mitglied oder Dienstkonto, das die Linie aufrufen darf, das neue Modell nicht aufrufen, bleibt sie, und ihr Panel sagt warum. **Zurück zu …** führt die Linie zu dem Modell zurück, auf das sie vorher zeigte, und legt sie fest. Jeder Wechsel steht im [Audit-Log](organizations-and-projects.md#audit-log-lesen), und die Benachrichtigung **Wechsel von Modelllinien** und die [Webhook-Ereignisse](webhooks.md) `line.moved` und `line.move_available` melden ihn. Das [Anfrageprotokoll](request-logs.md) zeigt das Modell, das geantwortet hat, und die Linie, die die App nannte.

## Modell entfernen

Wählen Sie **Aus dem Katalog entfernen** im Sheet eines Modells. Kaeso lehnt Anfragen nach dem Modell ab sofort ab, und Modelllisten, die es nennen, verlieren es. Aliasse, die nur zu ihm führen, werden gelöscht; Routen, die auch andere Modelle nutzen, überspringen es.

## Alias erstellen

Ein Alias ist ein eigener Name des Projekts für ein Modell, etwa `fast`. Apps senden ihn als Modell, und seine Route wählt das antwortende Modell, sodass Sie Modelle wechseln, ohne die Apps anzufassen.

Wählen Sie auf dem Tab **Aliasse** **Alias erstellen**. Der Routen-Editor füllt die Seite: Benennen Sie den Alias und wählen Sie unter **Beginnen mit** eine Form (ein Modell, eine Fallback-Kette, nach einem Header, lange Prompts zu einem anderen Modell, einen A/B-Test, das günstigste oder das schnellste Modell), oder wählen Sie das Modell des ersten Schritts und fügen Sie mit **+** Fallbacks, Bedingungen, Aufteilungen und Bestes-Schritte hinzu ([Alias-Routen](../concepts/alias-routes.md)). Ein Name hat 1 bis 200 Zeichen, ohne Leerzeichen und ohne `/`, und darf sich von dem eines anderen Alias nicht nur in Groß- und Kleinschreibung, `_` oder `-` unterscheiden ([Namen, wie Apps sie zeigen](#namen-wie-apps-sie-zeigen)). Ein Alias hat Vorrang vor einem gleichnamigen Modell, und die Liste kennzeichnet ihn mit **Verdeckt ein Modell**.

Um mit einem bestehenden Alias zu beginnen, wählen Sie **Duplizieren** im Menü seiner Zeile oder im Kopf des Routen-Editors. Der Editor öffnet sich mit seiner Route, ungespeichert, unter dem ersten freien Namen wie `fast-copy`; Speichern erstellt einen zweiten Alias und lässt den ersten, wie er war.

Bedingungen und Aufteilungen verzweigen nach unten, ihre Zweige nebeneinander; die Fallbacks eines Modells hängen auf einer gestrichelten Linie darunter, in der Reihenfolge, in der sie versucht werden, sodass die Route so schmal bleibt wie ihre breiteste Reihe von Schritten. Das Menü eines Schritts, über sein **⋯** oder mit Umschalt F10, setzt einen Schritt davor, lässt ein Modell früher oder später versuchen, tauscht **Dann** und **Sonst** einer Bedingung oder entfernt ihn. ⌘Z macht rückgängig, ⌘⇧Z wiederholt und ⌘S speichert. Das Panel eines Modellschritts setzt sein Timeout und **Erneut versuchen**: wie oft er sein Modell nach einem kurzen Ausfall erneut versucht, oder **Einstellung des Projekts**. Das Panel eines Bestes-Schritts legt fest, wonach er seine Zweige vergleicht, und zeigt den aktuellen Wert jedes Zweigs, alle 15 Sekunden neu gelesen.

Anfragen nehmen die Route, sobald Sie **Speichern** wählen. Vorher zeigt **Änderungen**, was Speichern ändern würde: den gespeicherten Alias neben dem Entwurf, Zeile für Zeile. **Audit-Log** ist das [Audit-Log](organizations-and-projects.md#audit-log-lesen) nur dieses Alias: wer ihn wann erstellt, geändert oder gelöscht hat, gefiltert nach Akteur und Tagen. Wählen Sie einen Eintrag, um den Alias davor und danach zu sehen; **Diese Version wiederherstellen** holt diese Route zurück in den Editor, und sie gilt, sobald Sie speichern. **Anfragen ansehen** öffnet das [Anfrageprotokoll](request-logs.md), gefiltert auf diesen Alias, für alle, die es lesen dürfen.

### Eine Route testen

**Testen** hat zwei Modi. **Echte Anfrage** schickt eine Nachricht als Sie durch die Route, gespeichert oder nicht, mit den Headern, die Sie hinzufügen. Die Fläche färbt jeden Schritt, den die Anfrage versuchte, nach seiner Antwort: grün für einen 2xx-Status, gelb für einen 4xx und rot für einen 5xx, mit dem Status und, bei einem gescheiterten Schritt, seiner Dauer. Das Panel listet die genommenen Schritte und dann die Antwort. Die Anfrage zählt gegen Ihre Limits, wird dem Projekt berechnet und erscheint im [Anfrageprotokoll](request-logs.md) mit der Quelle **Playground**; **Im Anfrageprotokoll öffnen** zeigt sie. **Vorschau** beschreibt stattdessen eine Anfrage (ihr API-Format, ihre Eingabe-Tokens, was sie nutzt, ihren API-Schlüssel und ihre Header) und hebt die Schritte hervor, die sie nähme, jedes Modell mit seinem Versuch; nichts wird gesendet. **Neu ziehen** zieht die Aufteilungen neu, die eine Anfrage für sich zieht.

Eine Aufteilung je Aufrufer hält jeden Aufrufer auf einem Zweig, sodass alle Ihre echten Anfragen denselben Zweig nehmen, gleich welches Gewicht er hat; wählen Sie in der **Vorschau** einen API-Schlüssel, um zu sehen, wohin die Anfragen dieses Schlüssels gehen. Eine Aufteilung nach Header tut dasselbe für jeden Wert ihres Headers und zieht für eine Anfrage ohne ihn neu.

## Wie eine Anfrage ein Modell nennt

Kaeso sucht das Modell, das eine Anfrage nennt, in dieser Reihenfolge:

1. Ein Alias des Projekts: `fast`.
2. Ein Anbieter und ein Modell: `anthropic/claude-haiku-4-5`.
3. Eine Modell-ID: `claude-haiku-4-5`.
4. Der Name eines Alias, wie eine App ihn zeigt: `Opus 5.5` für den Alias `opus-5.5`.

Haben zwei Anbieter ein Modell mit derselben ID, verwenden Sie die Form `provider/model`. Kaeso trennt sie am ersten `/`, eine Modell-ID mit `/` bleibt also erhalten: `togetherai/Qwen/Qwen3.5-9B` meint `Qwen/Qwen3.5-9B` von Together AI.

Eine Modell-ID kann `/` enthalten, etwa OpenRouters `anthropic/claude-sonnet-4.5` oder Groqs `openai/gpt-oss-20b`. Kaeso sucht die Form Anbieter/Modell vor einer Modell-ID, daher geht ein Name, der mit der ID eines anderen Anbieters beginnt, an diesen Anbieter. Hat ein Projekt OpenRouters `openai/gpt-4o` und OpenAIs `gpt-4o`, ruft `openai/gpt-4o` OpenAI auf. Stellen Sie den Anbieter voran, um sicherzugehen: `openrouter/openai/gpt-4o` ruft immer das Modell von OpenRouter auf, `groq/openai/gpt-oss-20b` immer das von Groq.

### Namen, wie Apps sie zeigen

Manche Apps senden den Anzeigenamen eines Modells statt seiner ID. In Grok Build (früher Cursor) etwa sendet ein eigenes Modell namens `Opus 5.5` mit Kaeso als OpenAI-Basis-URL `"model": "Opus 5.5"`. Hat kein Alias, kein `provider/model` und keine Modell-ID genau diesen Namen, schreibt Kaeso ihn aus und sucht erneut unter den Aliassen. Es entfernt Leerzeichen am Anfang und Ende, schreibt den Namen klein und liest jede Folge aus Leerzeichen, `_` und `-` als ein `-`. So erreichen `Opus 5.5`, `opus 5.5` und `OPUS_5.5` alle den Alias `opus-5.5`.

Nur Aliasse werden so gefunden; eine Modell-ID braucht ihren genauen Namen. Das [Anfrageprotokoll](request-logs.md) zeigt den Namen, den die App gesendet hat, als angefragtes Modell und `opus-5.5` als Alias, und `/v1/models` listet den Alias als `opus-5.5`.

Zwei Aliasse, deren Namen sich nur in Groß- und Kleinschreibung, `_` oder `-` unterscheiden, hätten dieselbe Schreibweise. Kaeso lehnt daher einen neuen oder umbenannten Alias ab, dessen Schreibweise ein anderer Alias schon hat. Paare, die vorher gespeichert wurden, funktionieren mit ihren genauen Namen weiter, und die Liste kennzeichnet sie mit **Namenskonflikt**. Eine Anfrage mit ihrer gemeinsamen Schreibweise erhält 404 mit beiden Namen; benennen Sie einen davon um, dann erreicht sein alter Name den anderen.

## Nächste Schritte

- [Modelle aufrufen](../get-started/calling-models.md): Rufen Sie die Modelle Ihres Katalogs aus einer App auf.
- [Limits und Budgets](limits-and-budgets.md): Begrenzen Sie Anfragen, Token und Ausgaben eines Projekts oder eines Schlüssels.
- [Playground](playground.md): Vergleichen Sie Modelle nebeneinander, bevor Sie eines wählen.
