---
title: MCP-Server der Organisation
description: Fügen Sie die MCP-Server der Organisation hinzu, melden Sie sich an und prüfen Sie die Tools, die sie ändern.
order: 17
---

**MCP-Server** listet die Server, aus denen die Projekte Ihrer Organisation Tools beziehen können. Jede Zeile zeigt die Adresse des Servers, sein Kürzel, wie Kaeso verbunden ist oder was dem entgegensteht, seine Tools, die Projekte, die ihn nutzen, und wann Kaeso ihn zuletzt geprüft hat. Sie brauchen `mcp_servers.view`, um die Seite zu sehen (Pfad und Query jeder Adresse sind dabei maskiert, da eine Adresse den Schlüssel des Servers enthalten kann), und `mcp_servers.manage`, um vollständige Adressen zu sehen oder sie zu ändern ([MCP-Portal](../concepts/mcp-portal.md) erklärt die Teile).

## Einen Server hinzufügen

1. Öffnen Sie **MCP-Server** und wählen Sie **Server hinzufügen**.
2. Geben Sie die Streamable-HTTP-Adresse des Servers ein, etwa `https://mcp.example.com/mcp`, und wählen Sie **Adresse prüfen**. Kaeso zeigt, als was sich der Server ausgibt, seine MCP-Version, wie er sich anmeldet und wie viele Tools er listet.
3. Behalten oder ändern Sie Name und Kürzel. Das Kürzel steht für Clients vor den Tools des Servers, etwa `x__create_post`.
4. Wählen Sie, wie sich Kaeso anmeldet: **Ohne Anmeldung**, **Geheimer Header** oder **OAuth**, und ob das Konto **Gemeinsam** ist oder **Jede Person meldet sich an**.
5. Für einen gemeinsamen geheimen Header geben Sie Name und Wert des Headers ein. Für gemeinsames OAuth wählen Sie **Bei … anmelden**: Die Anmeldung öffnet sich in einem neuen Tab, aus einer Kaeso-App in Ihrem Browser, und der Dialog zeigt **Verbunden als** mit dem Konto, sobald Sie zurück sind.
6. Wählen Sie die Tools, die Projekte anbieten sollen. Schreibgeschützte Tools sind gewählt, destruktive sind markiert. **Tool-Änderungen automatisch freigeben** ist an; schalten Sie es aus, um jede Änderung des Servers zu prüfen.
7. Wählen Sie die Projekte, die den Server nutzen, und wählen Sie **Server hinzufügen**. Die gewählten Tools sind in diesen Projekten an.

Eine Adresse in einem privaten Netz funktioniert nur, wenn die Installation das Netz in `mcp_servers.allowed_networks` erlaubt ([Konfiguration](../self-hosting/configuration.md)). Einfaches `http` funktioniert nur in diesen Netzen. Für einen Server auf Ihrem eigenen Computer erlauben die Kaeso-App oder `kaeso local servers on` dessen Adresse, `host.docker.internal` ([Server auf Ihrem Computer erreichen](../cli/local.md#server-auf-ihrem-computer-erreichen)).

Nimmt der Autorisierungsserver des Servers weder Client-Metadatendokumente noch Registrierungen an, fragt der Dialog nach einer Client-ID und, bei einem vertraulichen Client, nach seinem Geheimnis. Registrieren Sie Kaeso dort mit der Weiterleitungs-URI `https://kaeso.example.com/oauth/upstream/callback`.

Kaeso meldet sich nur an `https`-Adressen aus den Anmelde-Metadaten des Servers an, oder an `http`-Adressen, wenn die Adresse des Servers selbst `http` ist.

## Erneut anmelden oder das Geheimnis ersetzen

Wählen Sie einen Server, um sein Sheet zu öffnen, das seinen Status, seine Verbindung und seine Tools zeigt; wählen Sie ein Tool, um [alles zu sehen, was seine Definition sagt](tools.md#tools-einschalten). Unter **Verbindung** startet **Erneut anmelden** eine neue OAuth-Anmeldung, und **Geheimnis ersetzen** setzt einen neuen Header. Ein Server, der die Anmeldung von Kaeso ablehnt, zeigt **Abgemeldet**, bis sich jemand anmeldet.

Bei einem Server, bei dem sich jede Person anmeldet, listet das Sheet keine Verbindung: Jede Person verbindet ihr eigenes Konto unter **Einstellungen** › **Konto** › **Verbindungen**. Die Tools des Servers erscheinen, sobald sich die erste Person verbunden hat.

## Tool-Änderungen

**Tool-Änderungen automatisch freigeben**, standardmäßig an, bietet die geänderte Definition eines Tools an, sobald Kaeso sie findet. Ist es aus, hält Kaeso jedes geänderte Tool stattdessen zur Prüfung zurück und benachrichtigt die Personen, die MCP-Server verwalten. Wer es einschaltet, während Tools auf Prüfung warten, gibt diese nach einer Bestätigung ebenfalls frei; das Audit-Log hält das Umschalten und jede Freigabe fest. Schalten Sie es für einen Server aus, den Sie nicht selbst betreiben, um jede Änderung zu prüfen, bevor Modelle sie sehen.

Das Sheet listet die Tool-Änderungen des Servers, die neueste zuerst, jeweils mit ihrem Ausgang: **Automatisch freigegeben**, von jemandem **Freigegeben** oder **Aus gelassen**, **Wartet auf Prüfung**, **Erneut geändert**, bevor jemand entschied, oder **Zurückgeändert** auf die freigegebene Definition. Das Audit-Log führt jede Änderung, die Kaeso selbst freigegeben hat, als **Geändertes Tool automatisch freigegeben**.

## Ein geändertes Tool prüfen

Ändert ein Server, der nicht automatisch freigibt, ein Tool, zeigt das Sheet, wie viele Tools warten, und listet sie zuerst, jedes mit **Prüfen**. Die Prüfung zeigt, was sich an Titel, Beschreibung, Ein- und Ausgabeschema und Hinweisen geändert hat, mit dem Hash der freigegebenen und der aktuellen Definition unter **Prüfsummen**. Sie weist auf Adressen hin, die mit der Änderung dazukommen, zeigt immer die ganze Beschreibung, auch wenn sich nur etwas anderes geändert hat, und schreibt Zeichen aus, die niemand sieht, etwa `[U+202E]`, denn ein Modell liest auch sie.

- **Änderung freigeben** gibt die geprüfte Definition frei. Projekte, in denen das Tool an ist, bieten es wieder an.
- **Aus lassen** hält das Tool zurück und schaltet es in jedem Projekt aus.

Ändert der Server das Tool erneut, bevor Sie freigeben, wird nichts freigegeben, und Sie prüfen die neue Änderung.

## Einen Server ändern

- **Auf neue Tools prüfen** fragt den Server jetzt nach seinen Tools, statt bis zur nächsten Prüfung zu warten.
- **Projekte wählen** legt die Projekte fest, die den Server nutzen. Jedes Projekt wählt weiterhin seine eigenen Tools.
- **Bearbeiten** benennt den Server um oder ändert sein Kürzel. Ein neues Kürzel benennt jedes Tool für Clients um.
- **Löschen** entfernt den Server mit seinen Anmeldungen und Tools. Das Portal jedes Projekts bietet sie nicht mehr an.

## Nächste Schritte

- [Tools](tools.md): Schalten Sie die Tools eines Servers in einem Projekt ein und verbinden Sie Clients.
- [MCP-Portal](../concepts/mcp-portal.md): Erfahren Sie, wie Verbindungen, Prüfungen und Tool-Zugriff zusammenspielen.
