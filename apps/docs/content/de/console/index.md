---
title: Anleitungen
description: Verbinden Sie Anbieter, fügen Sie Modelle hinzu, vergeben Sie Schlüssel, setzen Sie Limits und verfolgen Sie Anfragen in der Konsole.
order: 2
---

Jede Anleitung behandelt eine Aufgabe, vom Verbinden eines Anbieters bis zum Protokoll einer Anfrage. Die meisten erledigen Sie in der Konsole, der Weboberfläche unter der Domain Ihrer Installation, etwa `https://kaeso.example.com`. Melden Sie sich mit Ihrer E-Mail-Adresse an; [Anmeldung und Single Sign-on](../self-hosting/sign-in.md) erklärt, was die Anmeldeseite anbietet.

Die Anleitungen folgen der Reihenfolge, in der ein neues Team sie braucht: zuerst Anbieter, Modelle und Schlüssel, dann Limits und Protokolle, dann die Werkzeuge für Qualität und Teams.

## In der Konsole zurechtfinden

Die Seitenleiste hat zwei Teile. Die schmale Leiste links ist immer da: Das Bild Ihrer Organisation oben wechselt die Organisation und öffnet die **Organisationseinstellungen**; darunter zeigt **Start** die Navigation, **Suchen** öffnet die Befehlspalette und **Einstellungen** zeigt alle Einstellungsseiten. An ihrem Fuß stehen die **Dokumentation**, das Budget des Monats und Ihr Bild. Ein Druck auf den Bereich, in dem Sie sind, oder [ blendet das Panel neben der Leiste aus und wieder ein.

Das Panel trägt den Namen der Organisation. **···** daneben öffnet die **Organisationseinstellungen**, und **+** erstellt, was Sie von dort aus erstellen dürfen: zuerst, was die Seite anbietet, auf der Sie sind, dann einen Schlüssel oder ein Dienstkonto im Projekt, ein Projekt, eine Einladung oder eine Organisation. Das Panel beginnt mit der **Übersicht** und den **Analysen** der Organisation, dann **Zuletzt geöffnet**, die Schlüssel, Modelle, Mitglieder, Dienstkonten und Anfragen, die Sie darin zuletzt geöffnet haben, und **Organisation** mit ihren Anbietern und MCP-Servern, unter **Mehr** ihre Mitglieder, Limits, das Audit-Log und die übrigen Einstellungen. Unter **Projekte** enthält jedes Projekt seine Seiten: seine Übersicht, Anfrageprotokolle, den Playground, API-Schlüssel und Modelle, seine übrigen Seiten unter **Mehr**. Das Projekt, in dem Sie sind, ist geöffnet; **Alle Projekte** am Ende öffnet die Projektseite. Abschnitte, Projekte und **Mehr** klappen über ihre Zeile ein, und die Seitenleiste merkt sich, was Sie eingeklappt haben; die Pfeiltasten bewegen sich durch die Zeilen, öffnen sie und klappen sie ein.

Der Ring am Fuß der Leiste zeigt, wie viel vom Ausgabenbudget des Monats die Organisation oder das Projekt verbraucht hat, wenn es eines hat, das alle Ausgaben ab dem 1. zählt, und Sie seine Limits und Kosten sehen dürfen; zeigen Sie darauf, nennt er den Anteil. Das Menü Ihres Bildes öffnet die **Kontoeinstellungen**, für Instanz-Admins die **Instanz**, **Feedback senden** und das Design. Was die Seitenleiste zeigt, hängt von Ihren [Rechten](members-and-roles.md) ab.

Drücken Sie ⌘K oder Strg+K, um Seiten, Schlüssel, Modelle und Mitglieder zu suchen, etwas zu erstellen oder Organisation oder Projekt zu wechseln. Fügen Sie die ID einer Anfrage ein, `req_…` aus ihrem Header `kaeso-request-id`, um sie im Anfrageprotokoll des aktuellen Projekts zu öffnen.

Hat kein Feld den Fokus, wirken auch einzelne Tasten, etwa `c` zum Erstellen auf der aktuellen Seite oder `g` `k` für die API-Schlüssel. Jede Seite eines Projekts hat ihre eigene `g`-Taste, etwa `g` `y` für den Playground. Drücken Sie `?`, um alle Tastenkürzel zu sehen, die dort wirken, wo Sie gerade sind, mit den Tasten der Anfrageprotokolle, Tool-Aufrufe und des Routen-Editors.

![Die Befehlspalette über der Übersicht eines Projekts, mit den Seiten des Projekts und ihren Tastenkürzeln](images/command-palette.webp "Die Befehlspalette listet zuerst die Seiten; tippen Sie, um Schlüssel, Modelle und Mitglieder zu suchen.")

Eine Liste, etwa der API-Schlüssel oder Mitglieder, ist ein einziger Tab-Stopp. Wechseln Sie die Zeile mit den Pfeiltasten oder `j` und `k`, und öffnen Sie sie mit Enter.

## Version und Neuigkeiten ansehen

**Info**, die letzte Seite der Einstellungen, steht allen offen. Sie zeigt die Version, die Ihre Installation ausführt, ob es eine Vorabversion ist und wann sie erschienen ist. **Neu in Kaeso** zeigt dort die Hinweise dieses Releases noch einmal.

**Für einen Fehlerbericht** nennt sie die eigene Version der Konsole sowie Ihren Browser und Ihr System; Instanz-Admins sehen auch, womit Kaeso installiert wurde. **Angaben kopieren** kopiert sie für ein Issue, und **Problem melden** öffnet das Issue-Formular von Kaeso auf GitHub. Instanz-Admins sehen außerdem, wie Updates installiert werden, wann Kaeso zuletzt aktualisiert wurde, wann sich das nächste Update-Fenster öffnet und ob ein Release auf sie wartet. Bei Updates von Hand führt **Updates öffnen** zu **Instanz** › **Updates**, um ein wartendes Release zu installieren.

Am Ende verlinkt die Seite die Website, die Dokumentation, das Änderungsprotokoll und den Quellcode sowie Lizenz, Hinweise und Sicherheitsrichtlinie.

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
- [Kaeso-App für den Mac](desktop-app.md): Nutzen Sie die Konsole in einem eigenen Mac-Fenster und wechseln Sie zwischen Ihren Installationen.
- [Kaeso-App für Windows und Linux](desktop-app-windows-linux.md): Nutzen Sie die Konsole unter Windows oder Linux in einem eigenen Fenster und wechseln Sie zwischen Ihren Installationen.
