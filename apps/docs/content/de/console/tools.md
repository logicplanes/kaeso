---
title: Tools
description: Wählen Sie die MCP-Tools, die das Portal eines Projekts anbietet, wer sie aufruft, und verbinden Sie Clients.
order: 16
---

**Tools** in einem Projekt legt fest, welche MCP-Server und Tools sein Portal anbietet, und verbindet Clients wie claude.ai damit. Sie brauchen `tools.view`, um die Seite zu sehen, `tools.manage`, um sie zu ändern, und `tools.use`, um Tools aufzurufen ([MCP-Portal](../concepts/mcp-portal.md) erklärt die Teile).

## Tools einschalten

1. Öffnen Sie die Seite **Tools** des Projekts. Der Tab **Tools** listet die Tools jedes Servers unter dem Server: was ein Tool tut, im ersten Satz der Beschreibung seines Servers, seinen Namen, seine Aufrufe der letzten 7 Tage und seinen Schalter. Drücken Sie auf die Zeile eines Servers, um seine Tools einzuklappen; ab 40 Tools sind die Server zunächst eingeklappt, außer denen, die etwas brauchen, oder dem einzigen. Kaeso merkt sich in Ihrem Browser, welche Sie einklappen.
2. Finden Sie ein Tool über seinen vollen Namen, seinen Titel oder seine Beschreibung, oder filtern Sie nach **Server**, **Zustand** und **Wirkung**. Die Liste kennzeichnet Tools, die **Destruktiv** sind, also Dinge löschen oder überschreiben können. Was ein Tool tut, gibt sein Server an; eine Garantie ist das nicht.
3. Schalten Sie ein Tool mit seinem Schalter ein, und das Portal bietet es sofort an. Für alle Tools eines Servers öffnen Sie die Zahl am Ende seiner Zeile, etwa **11 von 14 an**, und wählen Sie **Alle einschalten** oder **Alle ausschalten**; **Rückgängig** in der Meldung stellt wieder her, was vorher an war.

Ein Server, der etwas braucht, sagt es in seiner Zeile: **Abgemeldet**, **Nicht erreichbar** oder wie viele Tools auf Prüfung warten. Dürfen Sie MCP-Server verwalten, führt das zum Server unter [MCP-Server der Organisation](mcp-servers.md). Ein Tool mit **Wartet auf Prüfung** wird nicht angeboten: Sein Schalter ist grau, bis ein Admin [seine neue Definition geprüft](mcp-servers.md#ein-geändertes-tool-prüfen) hat, dann steht er wieder wie zuvor. Dürfen Sie sie prüfen, führen die Worte dorthin. **Alle ausschalten** schaltet es dauerhaft aus.

Wählen Sie ein Tool, um Folgendes zu sehen:

- seinen vollen Namen für Clients, mit einer Schaltfläche zum Kopieren;
- **Was es entgegennimmt**: jeden Parameter mit seinem Typ, ob er erforderlich ist oder welchen Standard er hat, und was er bedeutet. Sagt das Eingabeschema es nicht, stammt die Bedeutung aus der Parameterliste in der Beschreibung des Servers. **Eingabeschema** enthält das JSON;
- **Was der Server angibt**, jeden Hinweis mit seiner Bedeutung. Sagt ein Server nicht, ob ein Tool etwas ändert oder löscht, sagt Kaeso es auch nicht;
- seine Aufrufe, mit **Aufrufe ansehen**, das die [Anfrageprotokolle](request-logs.md) gefiltert auf das Tool öffnet;
- die **Ganze Beschreibung** des Servers.

## Einen Server nutzen

Der Tab **Server** listet die Server, die das Projekt nutzt, mit ihrer Verbindung, ihren Aufrufen der letzten 7 Tage und der Zahl ihrer eingeschalteten Tools; wählen Sie einen, um seine Tools zu sehen. **Sortieren** ordnet sie nach **Name**, **Tools an**, **Aufrufe in 7 Tagen** oder **Zuletzt genutzt**.

- **Einen Server nutzen** fügt einen Server der Organisation hinzu. Seine Tools sind zunächst aus. Sie brauchen dafür auch `mcp_servers.view`.
- **Nicht mehr nutzen** nimmt die Tools des Servers aus dem Portal. Nutzen Sie ihn wieder, sind alle Tools aus.

## Einen Client verbinden

Der Tab **Verbinden** zeigt die Portaladresse, etwa `https://kaeso.example.com/mcp/proj_…`, mit einer Schaltfläche zum Kopieren.

1. Wählen Sie **Hinzufügen** neben dem Client: Claude, ChatGPT, Grok Build (früher Cursor) oder GitHub Copilot. Der Dialog zeigt die Schritte dieses Clients mit der Adresse.
2. Fügen Sie die Adresse im Client hinzu. Der Client öffnet Ihren Browser, in dem Sie sich bei Kaeso anmelden.
3. Prüfen Sie, worum der Client bittet, und wählen Sie dann **Verbinden**. Die Zustimmungsseite nennt jeden Server mit der Zahl seiner Tools, die der Client aufrufen kann, klappt zu den Namen der Tools auf und listet die Server, bei denen Sie noch Ihr eigenes Konto verbinden müssen.

**Verbundene Clients** listet jeden Client, den jemand verbunden hat, wer ihn verbunden hat, wo er seine Anmeldungen empfängt und wann er verbunden und zuletzt genutzt wurde. **Trennen** beendet seine Tokens sofort.

Ihr eigener Agent ruft das Portal mit einem API-Schlüssel auf, der die Fähigkeit **Tools** hat. Schalten Sie sie ein, wenn Sie [einen Schlüssel erstellen](api-keys.md#schlüssel-erstellen).

## Festlegen, wer welches Tool aufruft

Jedes Mitglied, jedes Dienstkonto und jeder Schlüssel darf jedes Tool aufrufen, das das Projekt anbietet, sofern es `tools.use` hat. Um das einzuschränken, öffnen Sie das Mitglied, das Dienstkonto oder den Schlüssel und bearbeiten den Abschnitt **Tools**: Schalten Sie **Jedes Tool, das das Projekt anbietet** aus und wählen Sie die Tools. Die Tools eines Schlüssels liegen immer innerhalb derer seines Inhabers.

## Nächste Schritte

- [MCP-Server der Organisation](mcp-servers.md): Fügen Sie Server hinzu, melden Sie sich bei ihnen an und prüfen Sie geänderte Tools.
- [MCP-Portal-API](../api/mcp-portal.md): Schlagen Sie Anmeldung, Versionen und Fehler des Portals nach.
- [Limits und Budgets](limits-and-budgets.md): Begrenzen Sie die Tool-Aufrufe pro Minute für ein Projekt, ein Mitglied oder einen Schlüssel.
