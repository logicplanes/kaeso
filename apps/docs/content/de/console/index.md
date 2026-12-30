---
title: Anleitungen
description: Verbinden Sie Anbieter, fügen Sie Modelle hinzu, vergeben Sie Schlüssel, setzen Sie Limits und verfolgen Sie Anfragen in der Konsole.
order: 2
---

Jede Anleitung behandelt eine Aufgabe, vom Verbinden eines Anbieters bis zum Protokoll einer Anfrage. Die meisten erledigen Sie in der Konsole, der Weboberfläche unter der Domain Ihrer Installation, etwa `https://kaeso.example.com`. Melden Sie sich mit Ihrer E-Mail-Adresse an; [Anmeldung und Single Sign-on](../self-hosting/sign-in.md) erklärt, was die Anmeldeseite anbietet.

Die Anleitungen folgen der Reihenfolge, in der ein neues Team sie braucht: zuerst Anbieter, Modelle und Schlüssel, dann Limits und Protokolle, dann die Werkzeuge für Qualität und Teams.

## In der Konsole zurechtfinden

Die Seitenleiste hat zwei Teile. Die schmale Leiste führt zu den Bereichen der Konsole: **Start** für die Organisation, **Projekt** für das Projekt, in dem Sie zuletzt waren, und **Einstellungen** für Ihr Konto, die Organisation und die Instanz. Jeder Bereich öffnet sich dort, wo Sie ihn verlassen haben. Das Bild der Organisation oben wechselt die Organisation, **Suchen** darunter öffnet die Befehlspalette. Unten stehen die Dokumentation und Ihr Bild, dessen Menü ebenfalls zu den **Einstellungen** führt und Sie abmeldet.

Daneben stehen die Seiten des Bereichs, in dem Sie sind; ruht der Mauszeiger auf einem anderen Bereich, sehen Sie dessen Seiten, ohne Ihre zu verlassen. **Start** enthält die eigenen Seiten der Organisation und ihre Projekte. Bei mehr als 20 Projekten zeigt sie die fünf, die Sie in diesem Browser zuletzt geöffnet haben, und alle hinter **Alle Projekte**. Die Seiten eines Projekts stehen in drei Gruppen: zuerst die für die tägliche Arbeit, dann **Gateway** für das, was das Projekt bereitstellt, und **Verwaltung** für seine Mitglieder, das Audit-Log und die Einstellungen. Der Name des Projekts darüber wechselt zu einem anderen Projekt und behält die Seite bei. **Einstellungen** ist eine Liste mit einer Suche darüber: zuerst die Seiten Ihres Kontos, dann unter ihrem Namen die der Organisation, dann für Instanz-Admins die der Instanz. Mit `instanz updates` finden Sie eine Seite auch danach, wessen sie ist. Das **+** neben einer Überschrift erstellt, was darunter gehört.

**Zuletzt geöffnet** führt die Schlüssel, Modelle, Mitglieder, Dienstkonten und Anfragen auf, die Sie zuletzt geöffnet haben. Das Menü hinter **…** neben einem Projekt oder Eintrag, oder ein Rechtsklick, heftet ihn oben an oder kopiert seinen Link.

Eine kleine Markierung neben einer Seite sagt, dass dort etwas auf Sie wartet, und ihr Tooltip nennt den Grund: ein zu über 90 % verbrauchtes Budget, einer Ihrer Schlüssel, der bald abläuft, ein abgemeldetes Anbieterkonto oder, für Instanz-Admins, eine neue Version.

Klicken Sie auf den Bereich, in dem Sie sind, oder drücken Sie `[`, um die Seiten auszublenden und wieder einzublenden; solange sie ausgeblendet sind, blendet ein Bereich, auf dem der Mauszeiger ruht, seine Seiten über dem Inhalt ein. An der Kante ziehen Sie sie breiter oder schmaler, ein Doppelklick stellt die übliche Breite wieder her. ⌥1 bis ⌥3 oder Alt+1 bis Alt+3 öffnen die Bereiche, außer in einem Browser unter Linux, der mit diesen Tasten seine Tabs wechselt. In einem Fenster unter 1.080 Pixeln sind die Seiten zunächst ausgeblendet, unter 960 öffnen sie sich immer über dem Inhalt: mit der Taste vor dem Namen der Seite, mit `[` oder mit einem Klick auf den Bereich, in dem Sie sind. Wählen Sie eine Seite, klicken Sie daneben oder drücken Sie Escape, und sie verschwinden. Auf einem Tablet zeigt das erste Tippen auf einen Bereich seine Seiten, das zweite öffnet ihn. Was die Seitenleiste zeigt, hängt von Ihren [Rechten](members-and-roles.md) ab.

Auf einem Smartphone öffnet die Taste oben links dieselben Seiten als Menü über den ganzen Bildschirm. Unten stehen die Bereiche, dazu **Hilfe**, und das Feld oben findet, was die Befehlspalette findet. Am Ende der **Einstellungen** steht **Abmelden**. Tippen Sie auf den Namen des Projekts, um zu sehen, was Sie zuletzt geöffnet haben, sowie Ihre anderen Projekte und Ihre Organisationen. Wischen Sie nach links oder gehen Sie zurück, um das Menü zu schließen.

Die wichtigste Taste einer Seite steht dort oben, ist rund und zeigt nur ihr Bild, etwa **+** für **Schlüssel erstellen**. Mehrere weitere stehen hinter **…**.

Drücken Sie ⌘K oder Strg+K, um Seiten, Schlüssel, Modelle und Mitglieder zu suchen, etwas zu erstellen oder Organisation oder Projekt zu wechseln. Zuerst steht dort, was Sie zuletzt verwendet haben. Fügen Sie die ID einer Anfrage ein, `req_…` aus ihrem Header `kaeso-request-id`, um sie im Anfrageprotokoll des aktuellen Projekts zu öffnen.

Tippen Sie die ersten Buchstaben, ein Wort mit einem Tippfehler oder ein anderes Wort für die Seite: `Budget` findet **Limits**. Die Pfeiltasten wählen eine Zeile, Enter öffnet sie, und die Rücktaste führt bei leerem Feld aus einer Liste wie **Projekt wechseln** zurück. Die letzte Zeile sucht in dieser Dokumentation nach dem, was Sie getippt haben.

Hat kein Feld den Fokus, wirken auch einzelne Tasten, etwa `c` zum Erstellen auf der aktuellen Seite oder `g` `k` für die API-Schlüssel. Jede Seite eines Projekts hat ihre eigene `g`-Taste, etwa `g` `y` für den Playground. Drücken Sie `?`, um alle Tastenkürzel zu sehen, die dort wirken, wo Sie gerade sind, mit den Tasten der Anfrageprotokolle, Tool-Aufrufe und des Routen-Editors.

![Die Befehlspalette mitten über der Übersicht eines Projekts, mit dem zuletzt Geöffneten, dem, was sich erstellen lässt, und weiteren Zielen](images/command-palette.webp "Die Befehlspalette beginnt mit dem, was Sie zuletzt geöffnet haben; tippen Sie, um Seiten, Schlüssel, Modelle und Mitglieder zu suchen.")

Eine Liste, etwa der API-Schlüssel oder Mitglieder, ist ein einziger Tab-Stopp. Wechseln Sie die Zeile mit den Pfeiltasten oder `j` und `k`, und öffnen Sie sie mit Enter.

## Version und Neuigkeiten ansehen

**Info**, die letzte Seite der Einstellungen, steht allen offen. Sie nennt die Version, die Ihre Installation ausführt und die beim Anklicken die Notizen des Releases öffnet, und führt zur Lizenz mit den Hinweisen zu Drittsoftware, zu dieser Dokumentation und zum Quellcode. **Problem melden** zeigt die Version, Instanz-Admins auch, wie Kaeso installiert ist, und Ihren Browser: **GitHub öffnen** beginnt eine Meldung, in der diese Angaben schon stehen, und **Angaben kopieren** kopiert sie. Ob Kaeso aktuell ist, steht unter **Einstellungen** › **Instanz** › **Updates**.

**Stimmt etwas nicht?** sagt in einer Zeile, welches Kaeso Sie mit welchem Browser und System verwenden; Instanz-Admins sehen auch, womit Kaeso installiert wurde. Klicken Sie auf die Zeile, um alles zu lesen, mit der eigenen Version der Konsole. **Angaben kopieren** kopiert es für ein Issue, und **Problem melden** öffnet das Issue-Formular von Kaeso auf GitHub. Hat die Konsole eine andere Version als das Gateway, sagt es die Seite und bittet Sie, sie neu zu laden.

Am Ende verlinkt die Seite die Dokumentation, das Änderungsprotokoll, die Website und den Quellcode sowie Lizenz, Hinweise und Sicherheitsrichtlinie.

## Nächste Schritte

- [Anbieter-Schlüssel](provider-keys.md): Verbinden Sie Ihre Schlüssel für Modellanbieter und wählen Sie, welche Projekte welchen nutzen.
- [Modelle und Aliasse](models-and-aliases.md): Wählen Sie die Modelle, die ein Projekt aufrufen darf, und geben Sie ihnen eigene Namen.
- [Aliasse und Modellnamen](aliases.md): Geben Sie Modellen eigene Namen, mit Routen, Fallbacks und Modelllinien.
- [API-Schlüssel](api-keys.md): Erstellen Sie Schlüssel für Apps und Skripte, begrenzen Sie sie und schalten Sie sie ab.
- [Limits und Budgets](limits-and-budgets.md): Begrenzen Sie Anfragen, Token und Ausgaben eines Projekts, eines Mitglieds oder eines Schlüssels.
- [Anfrageprotokolle](request-logs.md): Finden Sie jede Anfrage, exportieren Sie Protokolle und wählen Sie, was bleibt.
- [Eine Anfrage lesen](read-a-request.md): Sehen Sie, was eine Anfrage gesendet und zurückbekommen hat, wohin ihre Zeit und ihre Kosten gingen und wie sie den Cache genutzt hat.
- [Protokolle aufbewahren, exportieren und löschen](log-retention.md): Legen Sie fest, was wie lange bleibt, exportieren Sie Protokolle und löschen Sie sie.
- [Playground](playground.md): Vergleichen Sie bis zu vier Modelle nebeneinander.
- [Guardrails](guardrails.md): Lassen Sie eigene Dienste Anfragen prüfen, bevor ein Modell sie erhält, und Antworten, bevor Apps sie erhalten.
- [Prompts](prompts.md): Bewahren Sie die Prompts eines Projekts in Versionen auf und labeln Sie die, die Apps erhalten.
- [Datensätze](datasets.md): Sammeln Sie Testanfragen mit dem, was eine gute Antwort enthält, von Hand, aus einer Datei oder aus dem Anfrageprotokoll.
- [Evals](evals.md): Senden Sie einen Datensatz an Modelle und Prompt-Versionen und vergleichen Sie die Bewertungen ihrer Antworten.
- [Antwort-Cache](response-cache.md): Beantworten Sie wiederholte, gleiche Anfragen aus einer gespeicherten Antwort.
- [Webhooks](webhooks.md): Senden Sie die Benachrichtigungen der Organisation signiert an Bereitschaftstools, Chat und Skripte.
- [Tools](tools.md): Wählen Sie die MCP-Tools, die das Portal eines Projekts anbietet, wer sie aufruft, und verbinden Sie Clients.
- [MCP-Server der Organisation](mcp-servers.md): Fügen Sie die MCP-Server der Organisation hinzu, melden Sie sich an und prüfen Sie die Tools, die sie ändern.
- [Eigene Anbieter](custom-providers.md): Fügen Sie einen eigenen Server, etwa ein selbst betriebenes vLLM oder einen internen Proxy, als Anbieter hinzu.
- [Selbst betriebene Modellserver](model-servers.md): Sehen Sie, was Kaeso über Ollama, vLLM, llama.cpp und andere Server weiß, und erreichen Sie einen neben dem Gateway.
- [Organisationen und Projekte](organizations-and-projects.md): Erstellen Sie Organisationen und Projekte, verbinden Sie Single Sign-on und verwalten Sie ihre Einstellungen.
- [Single Sign-on](single-sign-on.md): Verbinden Sie Ihren Identitätsanbieter, verifizieren Sie Domains, legen Sie Mitglieder an und verlangen Sie Single Sign-on.
- [Mitglieder und Rollen](members-and-roles.md): Laden Sie Personen ein, geben Sie ihnen Rollen und Rechte, und erstellen Sie Dienstkonten.
- [Nutzung ablesen und teilen](share-usage.md): Lesen Sie Anfragen, Token und Kosten über die Zeit, und teilen Sie schreibgeschützte Links mit Personen ohne Konto.
- [Konto und Sprache](account.md): Schützen Sie Ihr Konto und wählen Sie Design und Sprache.
- [Instanzverwaltung](instance-administration.md): Verwalten Sie Benutzer, Organisationen, Einstellungen und Updates der Installation.
- [Kaeso-App für den Mac](desktop-app.md): Nutzen Sie die Konsole in einem eigenen Mac-Fenster, betreiben Sie ein Kaeso auf Ihrem Mac und wechseln Sie zwischen Ihren Installationen.
- [Kaeso-App für Windows und Linux](desktop-app-windows-linux.md): Nutzen Sie die Konsole unter Windows oder Linux in einem eigenen Fenster und wechseln Sie zwischen Ihren Installationen.
