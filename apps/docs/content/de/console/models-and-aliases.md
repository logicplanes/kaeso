---
title: Modelle und Aliasse
description: Wählen Sie die Modelle, die ein Projekt aufrufen darf, passen Sie ihre Werte an und geben Sie ihnen eigene Namen.
order: 2
---

Wählen Sie die Modelle, die die Schlüssel eines Projekts aufrufen dürfen, und geben Sie ihnen eigene Namen. Der Katalog des Projekts auf seiner Seite **Modelle** listet diese Modelle, und eine Anfrage nach jedem anderen lehnt Kaeso ab. Modelle, ihre Werte und Aliasse zu ändern erfordert das Recht **Modelle verwalten**.

![Die Seite Modelle eines Projekts mit jedem Modell, seinem Anbieter, seinem Kontextfenster und seinen Preisen](images/models.webp "Modelle: der Katalog des Projekts mit den Preisen jedes Modells.")

## Modelle hinzufügen

Wählen Sie **Modelle hinzufügen**, wählen Sie dann in der durchsuchbaren Liste neben dem Suchfeld einen Anbieter und durchsuchen Sie seine Modelle. Die von Ihrer Organisation verbundenen Anbieter stehen zuerst. Der Dialog merkt sich den Anbieter, bis Sie die Konsole neu laden oder sich abmelden. Bevor Sie einen wählen, beginnt er beim ersten Anbieter, für den die Organisation einen Schlüssel hat. Hat die Organisation keinen [Anbieter-Schlüssel](provider-keys.md) für ihn, weist der Dialog darauf hin, dass Anfragen an seine Modelle fehlschlagen, bis jemand einen hinzufügt.

Der Dialog listet die Modelle, die neuesten zuerst, jedes mit seinem Kontextfenster sowie seinen Eingabe- und Ausgabepreisen. Ein Router, ein Modell, das für jede Anfrage ein anderes Modell wählt, etwa `standardcompute` von Standard Compute, steht an erster Stelle und ist mit **Router** markiert. Passen mehr als 50 Modelle, zeigt er die ersten 50 und sagt, wie viele passen, sodass Sie sie mit der Suche eingrenzen. Wählen Sie eines oder mehrere aus und fügen Sie sie hinzu. **Veraltete anzeigen** listet auch veraltete Modelle, und **Werte prüfen** zeigt die Werte eines Modells, bevor Sie es hinzufügen.

Jedes Modell bringt seine Preise, Limits und Fähigkeiten von [KPMR](../kpmr/index.md) mit, der Kaeso Provider & Model Registry. Zwei Abkürzungen decken den Rest ab:

- **Alle aktuellen OpenAI-Modelle hinzufügen**, ebenso für jeden anderen Anbieter, fügt jedes nicht veraltete Text- und Embeddings-Modell des Anbieters hinzu. Modelle, die schon im Katalog sind, überspringt es, und später erscheinende Modelle fügt es nicht hinzu. Der Dialog sagt, wie viele Modelle er hinzufügt, und warnt vor 50 oder mehr.
- **Eigenes Modell hinzufügen** fügt ein Modell per ID hinzu. Kennt KPMR es nicht, geben Sie Eingaben und Ausgaben, Limits, Preise und das API-Format an, mit dem Kaeso es aufruft. Eine ID darf nicht `.` oder `..` sein und keines davon zwischen Schrägstrichen enthalten, weil eine URL diesen Teil verwirft.

Für einen [eigenen Anbieter](custom-providers.md#seine-modelle-hinzufügen) Ihrer Organisation listet der Dialog stattdessen die Modell-IDs, die die Modellliste des Anbieters nennt. Er trägt die Limits, Fähigkeiten und Preise ein, die er findet, und Sie prüfen sie oder geben ein, was fehlt ([Preise aus der Liste](custom-providers.md#preise-aus-der-liste)).

Die Installation hält die Daten von KPMR selbst aktuell und fragt standardmäßig etwa jede Minute nach Änderungen ([wie oft](../kpmr/sync.md#wie-oft-das-gateway-fragt)), und Instanz-Admins sehen ihren Stand unter [System](instance-administration.md#system-prüfen). Ein Modell, das KPMR nicht mehr führt, bleibt mit seinen letzten bekannten Werten im Katalog und ist als **Nicht mehr gelistet** markiert. Ein Modell, das KPMR als veraltet kennzeichnet, ist als **Veraltet** markiert, und eines mit Abschaltdatum als **Abschaltung** mit dem Tag; der Tab **Läuft aus** zeigt, wer sie noch aufruft, und stellt auf ihre Nachfolger um ([Modell-Lebenszyklus](../concepts/model-lifecycle.md)).

## Ein Modell finden

Der Tab **Katalog** gruppiert die Modelle nach Anbieter. Grenzen Sie ihn auf einen Anbieter ein, auf eine Fähigkeit wie **Tool-Aufrufe** oder **Bildeingabe**, nach **Status** auf die Modelle, die der Anbieter nicht bereitstellt (**Nicht verfügbar**) oder die KPMR als veraltet markiert oder nicht mehr listet, oder mit **Nur angepasste** auf Modelle, deren Werte in diesem Projekt geändert sind. Findet **Verfügbarkeit prüfen** nicht verfügbare Modelle, listet **Anzeigen** in seiner Meldung sie auf. Auf einem Smartphone liegen diese Filter und das Sortiermenü unter **Filter**, und die gesetzten Filter stehen darunter: Tippen Sie auf einen, um ihn zu entfernen. Das Sortiermenü ordnet die Modelle jedes Anbieters nach **Modell-ID**, **Eingabepreis** oder **Neueste zuerst**.

Mit dem Recht, die Nutzung zu sehen, zeigt jedes Modell seine Anfragen der letzten 30 Tage, mit dem Recht, Kosten zu sehen, auch deren Kosten. Diese Zahlen erscheinen ab 1.280 Pixeln Fensterbreite; ab 1.440 Pixeln kommt eine Linie der letzten 14 Tage dazu. Auf einem Smartphone zeigt jedes Modell seine Kosten oder, ohne das Recht, Kosten zu sehen, seine Anfragen.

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

Das Sheet eines Modells zeigt unter **Verwendete Werte** jeden Wert mit seiner Herkunft: von KPMR, aus einem eigenen Wert dieses Projekts oder bei Preisen aus dem eigenen Preis des Projekts. **Werte anpassen** ändert die Werte nur für dieses Projekt, und **Auf KPMR zurücksetzen** stellt einen Wert der Quelle wieder her. Preise legen Sie unter [Preise](#preise) fest: **Preis ändern** im Sheet öffnet sie mit dem Modell. Hat jemand anderes das Modell geändert, nachdem sein Sheet geladen wurde, meldet das Speichern dies und lädt die aktuellen Werte, sodass Sie Ihre Änderung erneut vornehmen können. **Im Playground ausprobieren** im Sheet eines Modells, das der Playground aufrufen kann, öffnet den [Playground](playground.md) mit diesem Modell. Seine Aliasse öffnen ihren Routen-Editor, und **Anfragen ansehen** und **Verlauf** öffnen die Anfragen an das Modell und seine Audit-Ereignisse.

- **Anzeigename.** Der Name, den die Konsole zeigt.
- **Eingaben, Ausgaben.** Eingaben: Text, Bilder, PDF, Audio und Video. Ausgaben: Text, Bilder, Audio und Embeddings. Kennt KPMR sie nicht, bleiben sie leer, und Kaeso lehnt keine Ein- oder Ausgabe ab; der Anbieter antwortet.
- **Kontext, Ausgabelimit.** Die Token-Limits des Modells. Ein eigenes Embedding-Modell hat kein Ausgabelimit ([eigene Anbieter](custom-providers.md#ein-embedding-modell-hinzufügen)).
- **Eingabe-, Ausgabe-, Cache-Lese-, Cache-Schreib- und Ein-Stunden-Cache-Schreibpreis.** Je Million Token, die von KPMR oder die [eigenen](#preise) des Projekts, gezeigt in der Währung der Organisation; Kaeso berechnet sie zum neuesten EZB-Kurs in US-Dollar ([Währungen](../concepts/currencies.md#preise)). Nutzung und Budgets rechnen mit den Preisen, die zum Zeitpunkt der Anfrage gelten. Der Cache-Schreibpreis ist der für fünf Minuten. Schreibzugriffe in Anthropics Ein-Stunden-Cache kosten den Ein-Stunden-Cache-Schreibpreis, den KPMR setzt, wo der Anbieter einen dokumentiert, etwa das Doppelte des Eingabepreises bei Anthropics Modellen. Ohne ihn, oder wenn das Projekt einen eigenen Eingabepreis setzt, kosten sie das Doppelte des Eingabepreises.
- **Preis pro Websuche.** Was jede Websuche, die der Anbieter ausführt, zusätzlich zu den Token kostet, etwa 0,01 $: der von KPMR oder der, den Sie im Formular eines eigenen Modells oder mit **Preis ändern** festlegen. Ohne ihn kennt der Protokolleintrag einer Anfrage, die gesucht hat, höchstens die Kosten der Token und führt zu diesem Preis ([Fehler und Kosten](read-a-request.md#fehler-und-kosten)). Wird er später festgelegt, bleiben frühere Anfragen, wie sie sind, denn es zählen die Preise, die zum Zeitpunkt der Anfrage gelten.
- **Preise für lange Prompts.** Die Preise, die KPMR für lange Prompts listet, etwa **Über 272K: 20,00 $ / 75,00 $** für Eingabe und Ausgabe. Ist der Prompt einer Anfrage samt gecachter Token länger als so viele Token, kosten alle Token der Anfrage samt Ausgabe diese Preise, in Nutzung und Budgets. Ein Preis, den eine Stufe offenlässt, ist der des Modells. Ein eigener Eingabe-, Ausgabe-, Cache-Lese- oder Cache-Schreibpreis des Projekts schaltet die Preise von KPMR für lange Prompts ab, sodass sein Preis für jeden Prompt gilt.
- **Preise für Audioeingabe und Audioausgabe.** Die Preise, die KPMR für Audio-Token listet, etwa für die Audioeingabe eines Transkriptionsmodells.
- **Preise für Bildeingabe, Bildausgabe und gecachte Bildeingabe; Preise pro Einheit.** Die Preise, die KPMR für Bild-Token und pro Bild, Megapixel, Zeichen, Sekunde, Minute, Stunde oder Video listet, etwa **$0.04 pro Bild der Ausgabe (low, 1K)**, **$0.143 pro Video der Ausgabe (720p, 5 s lang)** oder **$0.392 pro Sekunde der Ausgabe (pro, mit Ton, mit Stimmensteuerung)**. Ein Preis kann einen Modus, einen Stil, Stimmen, ein Eingabevideo, eine Pixelgrenze oder Clips über einer Länge nennen, und manche zählen Video-Token oder die Sekunden einer Echtzeitsitzung. Bild-Token, die ein Anbieter meldet, kosten die Bildpreise, und Bilder kosten die Preise pro Einheit, in Nutzung und Budgets gleichermaßen; ein Preis, den der Anbieter nur als Schätzung veröffentlicht, ist so gekennzeichnet. Ein eigener Token-Preis des Projekts ohne sie schaltet die von KPMR ab, außer dem Preis pro Websuche. Ein eigenes Bildmodell, dessen Ausgaben Bilder und kein Text sind, braucht seine Eingaben, Ausgaben und einen Preis pro Einheit oder einen Ausgabepreis.
- **Sendet als.** Das API-Format, mit dem Kaeso das Modell aufruft: Anthropic Messages, OpenAI Chat Completions, OpenAI Responses, OpenAI Embeddings, Gemini API, Gemini Embeddings oder ElevenLabs. Bei Gemini Enterprise Agent Platform beginnt ein neues eigenes Modell mit dem Format seiner Familie ([Hinweise zu Anbietern](../concepts/provider-notes.md)). Bleibt der Wert leer, geht eine Anfrage in einem Format, in dem der Anbieter das Modell nativ bedient, etwa die Anfrage einer Anthropic-App an DeepSeek, in diesem Format so, wie sie kam ([unterstützte Anbieter](../concepts/supported-providers.md#spalten)).
- **Tool-Aufrufe, Reasoning, strukturierte Ausgabe.** Was das Modell unterstützt. Kaeso lehnt eine Anfrage, die eines davon braucht, nur ab, wenn das Modell es bekanntlich nicht kann; weiß KPMR es nicht, geht die Anfrage an den Anbieter, der antwortet.
- **Temperatur.** Ob das Modell `temperature` annimmt.
- **Erzwungene Tool-Wahl.** Ob das Modell `tool_choice` mit `required`, `any` oder einem benannten Tool annimmt. Für ein Modell ohne diese Fähigkeit lehnt Kaeso solche Anfragen ab, bevor es den Anbieter aufruft.
- **Adaptives Denken, Aufwandsstufen.** Wie das Reasoning des Modells eingeschaltet wird und welche Stufen es annimmt.
- **Thinking-Bindung.** Ob ein Anthropic-Modell prüft, dass zurückgespieltes Denken aus derselben Unterhaltung stammt. Bei einem solchen Modell bittet Kaeso Anthropic, Denken zu verwerfen, das Apps in anderen Formaten verändert zurückschicken, statt die Anfrage scheitern zu lassen.
- **Zeitlimit.** Wie viele Sekunden eine Anfrage an dieses Modell dauern darf. Ohne Angabe gilt das Anfrage-Zeitlimit der Installation.
- **Modell-ID beim Anbieter.** Die ID, die Kaeso dem Anbieter statt der ID des Modells sendet, etwa den Namen eines Azure-Deployments, wenn er nicht die ID des Modells ist. Logs und Nutzung behalten die ID des Modells. Ohne Angabe wird die ID des Modells gesendet.
- **Veröffentlicht.** Das Veröffentlichungsdatum des Modells.

## Preise

**Modelle** › **Preise** listet, was das Projekt für jedes Modell je Million Token zahlt, den Preis des Projekts, wo es einen gesetzt hat, sonst den von KPMR, mit dem von KPMR daneben ([Projektpreise](../concepts/currencies.md#projektpreise)).

- **Preis festlegen** nimmt ein Modell, seine Preise je Million Token und pro Websuche in jeder Währung mit Kurs, einen Prozentsatz des Preises von KPMR für die leer gelassenen Preise, einen Beginn (jetzt oder den Beginn eines späteren Tages) und eine Notiz. **Jedes Modell** legt einen Prozentsatz für die Preise der Modelle eines Anbieters fest, die keinen eigenen Prozentsatz haben. Preise für lange Prompts und für jede andere Einheit setzen Sie über die Platform API oder `kaeso price set --body`; ein neuer Preis aus dem Dialog behält die des gültigen Preises.
- Der Preis eines Modells öffnet seine **Versionen**, jede mit dem, der sie gesetzt hat, wann und ihrer Notiz. **Preis ändern** setzt eine neue Version, **Preis entfernen** gibt dem Modell ab einem Beginn, den Sie wählen, wieder den Preis von KPMR, und **Geplanten Preis zurückziehen** zieht einen zurück, der noch nicht begonnen hat.
- **KPMR geändert** markiert einen Preis, dessen Preis bei KPMR sich geändert hat, seit das Projekt ihn gesetzt hat; der Preis des Projekts gilt weiter.
- **Als CSV exportieren** lädt die gültigen und geplanten Preise herunter, ohne Preise für lange Prompts und pro Einheit, ohne Versionen, die nur solche setzen, und ohne geplante Entfernungen. **CSV importieren** setzt jeden Preis einer solchen Datei auf einmal und lässt die Zeilen aus, die einen Preis wiederholen, den das Projekt schon hat, sodass eine exportierte und wieder importierte Datei nichts ändert; eine fehlerhafte Zeile importiert keinen. Ein neuer Preis behält die Preise für lange Prompts und pro Einheit des gültigen Preises, auch den pro Websuche, außer wenn die Zeile Preise in einer anderen Währung hat. Die Spalten sind `provider`, `model_id`, `starts_at`, `percent`, `currency`, die Token-Preise von `input_price` bis `output_audio_price` und `note`.

Preise zu ändern braucht **Preise verwalten** (`prices.manage`); wer die Modelle sieht, sieht ihre Preise. Ein eigenes Modell bekommt seine ersten Preise, wenn es angelegt wird.

## Entscheidungsmodelle

Ein Entscheidungsmodell beantwortet typisierte Fragen an `/v1/decisions`, `/v1/systemone` und `/v1beta/decisions` ([Decisions-API](../api/decisions.md)). Der Dialog zum Hinzufügen kennzeichnet solche Modelle mit **Entscheidungen**, und das Hinzufügen jedes aktuellen Modells lässt Modelle aus, die nur Entscheidungen treffen; fügen Sie diese einzeln hinzu. Das Blatt eines Modells nennt unter **Entscheidungen**, ob es nur Entscheidungen trifft, welche Fragetypen es beantwortet und seine Limits. Wählen Sie für ein eigenes Modell bei einem Anbieter mit Decisions-API unter **Ausgaben** die Option **Entscheidungen**; dann braucht es nur seine Eingaben und seinen Eingabepreis. Auch der [Playground](playground.md#entscheidungsmodelle-befragen) stellt ihnen typisierte Fragen.

## Modell entfernen

Wählen Sie **Aus dem Katalog entfernen** im Sheet eines Modells. Kaeso lehnt Anfragen nach dem Modell ab sofort ab, und Modelllisten, die es nennen, verlieren es. Aliasse, die nur zu ihm führen, werden gelöscht; Routen, die auch andere Modelle nutzen, überspringen es.

## Alias erstellen

Ein Alias ist der eigene Name des Projekts für ein Modell, etwa `fast`. Seine Route wählt das Modell, das antwortet, mit Fallbacks, Bedingungen und Aufteilungen. [Aliasse und Modellnamen](aliases.md) zeigt, wie Sie einen Alias erstellen und testen, wie Kaeso das Modell findet, das eine Anfrage nennt, und wie Modelllinien dem neuesten Modell einer Familie folgen.

## Nächste Schritte

- [Modelle aufrufen](../get-started/calling-models.md): Rufen Sie die Modelle Ihres Katalogs aus einer App auf.
- [Aliasse und Modellnamen](aliases.md): Geben Sie Modellen eigene Namen, mit Routen und Fallbacks.
- [Limits und Budgets](limits-and-budgets.md): Begrenzen Sie Anfragen, Token und Ausgaben eines Projekts oder eines Schlüssels.
- [Playground](playground.md): Vergleichen Sie Modelle nebeneinander, bevor Sie eines wählen.
