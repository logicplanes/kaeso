---
title: Aliasse und Modellnamen
description: Benennen Sie Modelle mit Aliassen und Modelllinien selbst, und sehen Sie, wie Kaeso das Modell findet, das eine Anfrage nennt.
order: 3
---

Geben Sie den Modellen eines Projekts eigene Namen. Ein Alias wie `fast` schickt jede Anfrage an das richtige Modell, mit Fallbacks, und eine Modelllinie wie `claude-opus-latest` folgt dem neuesten Modell einer Familie. Sie zu verwalten erfordert das Recht **Modelle verwalten**.

## Alias erstellen

Ein Alias ist ein eigener Name des Projekts für ein Modell, etwa `fast`. Apps senden ihn als Modell, und seine Route wählt das antwortende Modell, sodass Sie Modelle wechseln, ohne die Apps anzufassen.

Wählen Sie auf dem Tab **Aliasse** **Alias erstellen**. Der Routen-Editor füllt die Seite: Benennen Sie den Alias und wählen Sie unter **Beginnen mit** eine Form (ein Modell, eine Fallback-Kette, nach einem Header, lange Prompts zu einem anderen Modell, einen A/B-Test, das günstigste oder das schnellste Modell, oder Anfragen **Nach Schwierigkeit** oder **Nach Aufgabe** sortiert), oder wählen Sie das Modell des ersten Schritts und fügen Sie mit **+** Fallbacks, Bedingungen, Aufteilungen, Bestes-Schritte und Klassifizierungsschritte hinzu ([Alias-Routen](../concepts/alias-routes.md)). Ein Name hat 1 bis 200 Zeichen, ohne Leerzeichen und ohne `/`, und darf sich von dem eines anderen Alias nicht nur in Groß- und Kleinschreibung, `_` oder `-` unterscheiden ([Namen, wie Apps sie zeigen](#namen-wie-apps-sie-zeigen)). Ein Alias hat Vorrang vor einem gleichnamigen Modell, und die Liste kennzeichnet ihn mit **Verdeckt ein Modell**.

![Der Routen-Editor für den Alias sturdy: ein Startschritt, dann Claude Sonnet 5.5 mit zwei Fallback-Modellen darunter an gestrichelten Linien](images/alias-route.webp "Der Routen-Editor: Dieser Alias versucht ein Modell und weicht dann der Reihe nach auf zwei andere aus.")

Um mit einem bestehenden Alias zu beginnen, wählen Sie **Duplizieren** im Menü seiner Zeile oder im Kopf des Routen-Editors. Der Editor öffnet sich mit seiner Route, ungespeichert, unter dem ersten freien Namen wie `fast-copy`; Speichern erstellt einen zweiten Alias und lässt den ersten, wie er war.

Bedingungen und Aufteilungen verzweigen nach unten, ihre Zweige nebeneinander; die Fallbacks eines Modells hängen auf einer gestrichelten Linie darunter, in der Reihenfolge, in der sie versucht werden, sodass die Route so schmal bleibt wie ihre breiteste Reihe von Schritten. Das Menü eines Schritts, über sein **⋯** oder mit Umschalt F10, setzt einen Schritt davor, lässt ein Modell früher oder später versuchen, tauscht **Dann** und **Sonst** einer Bedingung oder entfernt ihn. ⌘Z macht rückgängig, ⌘⇧Z wiederholt und ⌘S speichert. Das Panel eines Modellschritts setzt sein Timeout und **Erneut versuchen**: wie oft er sein Modell nach einem kurzen Ausfall erneut versucht, oder **Einstellung des Projekts**. Das Panel eines Bestes-Schritts legt fest, wonach er seine Zweige vergleicht, und zeigt den aktuellen Wert jedes Zweigs, alle 15 Sekunden neu gelesen.

Ein Klassifizierungsschritt fragt ein Entscheidungsmodell, welches seiner Labels zu jeder Anfrage passt, und die Anfrage nimmt den Zweig dieses Labels, oder **Sonst**, wenn keines sicher genug passt ([Klassifizierung](../concepts/alias-routes.md#klassifizierung)). **+** bietet ihn nur dort an, wo er vor jedem Modell steht. Sein Panel wählt das **Entscheidungsmodell** aus den Modellen des Projekts, die Auswahlfragen beantworten; gibt es keines, sagt es, dass Sie im Tab **Modelle** ein Entscheidungsmodell hinzufügen. Jedes Label hat einen **Namen**, etwa `simple`, und **Anfragen, die dazu passen**, den Satz, an dem das Modell Anfragen unterscheidet; eine **Mindestsicherheit** macht ein Label strenger. **Label hinzufügen** fügt bis zu 8 hinzu. **Liest** wählt die letzte, die erste oder jede Nachricht des Nutzers, und **Auch den Systemprompt lesen** nimmt ihn hinzu. **Frage und Grenzen** enthält die Frage an das Modell, wie lange eine Anfrage auf das Label wartet und wie viel Text das Modell liest. Auf der Fläche trägt der Zweig jedes Labels dessen Namen, und **Sonst** hängt auf einer gestrichelten Linie unter dem Schritt.

Anfragen nehmen die Route, sobald Sie **Speichern** wählen. Vorher zeigt **Änderungen**, was Speichern ändern würde: den gespeicherten Alias neben dem Entwurf, Zeile für Zeile. **Audit-Log** ist das [Audit-Log](organizations-and-projects.md#audit-log-lesen) nur dieses Alias: wer ihn wann erstellt, geändert oder gelöscht hat, gefiltert nach Akteur und Tagen. Wählen Sie einen Eintrag, um den Alias davor und danach zu sehen; **Diese Version wiederherstellen** holt diese Route zurück in den Editor, und sie gilt, sobald Sie speichern. **Anfragen ansehen** öffnet das [Anfrageprotokoll](request-logs.md), gefiltert auf diesen Alias, für alle, die es lesen dürfen.

### Eine Route testen

**Testen** hat zwei Modi. **Echte Anfrage** schickt eine Nachricht als Sie durch die Route, gespeichert oder nicht, mit den Headern, die Sie hinzufügen. Die Fläche färbt jeden Schritt, den die Anfrage versuchte, nach seiner Antwort: grün für einen 2xx-Status, gelb für einen 4xx und rot für einen 5xx, mit dem Status und, bei einem gescheiterten Schritt, seiner Dauer. Das Panel listet die genommenen Schritte und dann die Antwort. Die Anfrage zählt gegen Ihre Limits, wird dem Projekt berechnet und erscheint im [Anfrageprotokoll](request-logs.md) mit der Quelle **Playground**; **Im Anfrageprotokoll öffnen** zeigt sie. **Vorschau** beschreibt stattdessen eine Anfrage (ihr API-Format, ihre Eingabe-Tokens, was sie nutzt, ihren API-Schlüssel und ihre Header) und hebt die Schritte hervor, die sie nähme, jedes Modell mit seinem Versuch; nichts wird gesendet. **Neu ziehen** zieht die Aufteilungen neu, die eine Anfrage für sich zieht. Die Vorschau fragt kein Entscheidungsmodell: Wählen Sie das Label, das jeder Klassifizierungsschritt vergibt, oder **Sonst**, und die Fläche hebt diesen Zweig hervor. Eine echte Anfrage zeigt jedes Label, das das Entscheidungsmodell vergab, wie sicher es war und wie lange es dauerte, oder warum die Anfrage **Sonst** nahm.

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

## Nächste Schritte

- [Alias-Routen](../concepts/alias-routes.md): Sehen Sie, wie eine Route ausweicht, verzweigt und Anfragen aufteilt.
- [Modelle und Aliasse](models-and-aliases.md): Fügen Sie die Modelle hinzu, zu denen ein Alias leiten kann, und ändern Sie ihre Werte.
- [Anfrageprotokolle](request-logs.md): Finden Sie die Anfragen, die ein Alias bedient hat, und die Schritte, die er versucht hat.
