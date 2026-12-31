---
title: MCP-Server
description: Coding-Agenten mit Ihrer Installation verbinden, festlegen, was sie dürfen, und Tools und Anmeldung des MCP-Servers nachschlagen.
order: 16
---

Über den MCP-Server verwaltet ein Agent wie Claude Code oder Codex Ihre Installation mit der Platform API. Der Agent meldet sich über Ihren Browser an, und Sie legen fest, was er darf. Der Server antwortet unter `/mcp` auf der Domain Ihrer Installation.

Dieser Server verwaltet Kaeso selbst. Um Clients die Tools Ihrer eigenen MCP-Server zu geben, etwa das Posten auf X, nutzen Sie stattdessen das [MCP-Portal](mcp-portal.md) eines Projekts unter `/mcp/<Projekt-ID>`.

Fügen Sie ihn mit der Adresse Ihrer Installation zu Claude Code hinzu:

```bash
claude mcp add --transport http kaeso https://kaeso.example.com/mcp
```

Führen Sie dann `/mcp` in Claude Code aus und wählen Sie `kaeso`, um sich anzumelden. Ihr Browser öffnet die Konsole, die fragt, was der Agent darf. Nach **Autorisieren** stehen die Tools des Agenten bereit. Der Agent beginnt mit den Kern-Tools und findet die übrigen selbst; siehe [Toolsets](#toolsets).

## Clients

Jeder Client unten meldet sich selbst per OAuth an. Er findet die Anmeldung von Kaeso in der ersten Antwort des Servers, registriert sich und öffnet Ihren Browser, sodass Sie nie einen Schlüssel kopieren.

**Einstellungen** › **Konto** › **Agenten** in der Konsole zeigt die MCP-Adresse Ihrer Installation neben je einer Schaltfläche für Claude, Grok Build (früher Cursor) und GitHub Copilot. Jede öffnet die Schritte für diesen Client, mit der Adresse Ihrer Installation: **Zu Claude hinzufügen** sowie Befehl und Plugin für Claude Code, **Zu Grok Build hinzufügen** und **Zu VS Code hinzufügen** für GitHub Copilot.

### Claude Code

Der Befehl oben fügt den Server dem aktuellen Projekt hinzu. Mit `--scope user` steht er in jedem Projekt bereit. Claude Code lädt Tools erst, wenn seine Tool-Suche sie findet, daher kosten dort alle Kaeso-Tools wenig: Fügen Sie den Server als `https://kaeso.example.com/mcp?toolsets=all` hinzu, um alle zu listen. `/mcp` meldet an und meldet erneut an, nachdem Sie den Agenten widerrufen haben. Listet `/mcp` noch kein `kaeso`, starten Sie Claude Code neu.

Das Kaeso-Plugin fügt den Skill von Kaeso hinzu, der dem Agenten beibringt, wie er die Tools des Servers nutzt. Das Plugin enthält keinen Server, fügen Sie den Server also zusätzlich mit dem Befehl oben hinzu:

```text
/plugin install kaeso --marketplace logicplanes/kaeso
```

Damit Sie jede Version des Plugins erhalten, schalten Sie unter `/plugin` › **Marketplaces** die automatische Aktualisierung für den Marketplace `kaeso` ein.

### Claude im Web, auf dem Desktop und mobil sowie Cowork

Hier lassen sich keine Befehle ausführen, also fügen Sie Kaeso als benutzerdefinierten Connector hinzu. Claude erreicht ihn von den Servern von Anthropic aus. Die Adresse Ihrer Installation muss deshalb mit `https://` beginnen und aus jedem Netz erreichbar sein. Eine Installation unter `localhost`, in einem privaten Netz oder hinter einem VPN funktioniert nur in Claude Code.

Öffnen Sie **Customize** › **Connectors**, wählen Sie **Add custom connector**, geben Sie `Kaeso` als Namen und die MCP-Adresse Ihrer Installation ein, wählen Sie **Connect** und melden Sie sich an. Lassen Sie **Advanced settings** leer: Kaeso braucht keine Client-ID und kein Secret. Oder öffnen Sie diesen Link mit der prozentcodierten Adresse Ihrer Installation hinter `connectorUrl=`, der das Formular ausfüllt:

```text
https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=Kaeso&connectorUrl=https%3A%2F%2Fkaeso.example.com%2Fmcp
```

Die Schaltfläche **Zu Claude hinzufügen** der Konsole erstellt diesen Link mit der Adresse Ihrer Installation. Der Connector funktioniert im Web, in den Apps und in Cowork mit demselben Claude-Konto. In einem Team- oder Enterprise-Tarif fügt ein Inhaber Kaeso einmal in den Connector-Einstellungen der Organisation hinzu, danach verbindet jedes Mitglied ihn selbst.

Ein neues Gespräch hat dann die Tools. Fehlen sie, schalten Sie **Kaeso** im Tool-Menü unter dem Eingabefeld ein. Öffnet **Connect** nichts, erlauben Sie Pop-ups für claude.ai. Das Kaeso-Plugin im Verzeichnis von Claude fügt denselben Skill hinzu wie in Claude Code.

### Codex

Fügen Sie den Server in `~/.codex/config.toml` hinzu:

```toml
[mcp_servers.kaeso]
url = "https://kaeso.example.com/mcp"
```

Melden Sie sich dann in einem Terminal an:

```bash
codex mcp login kaeso
```

Codex sendet jedes gelistete Tool mit jedem Modellaufruf. Behalten Sie daher die Standardliste, und hängen Sie ein Toolset, das Sie täglich nutzen, an die Adresse an, etwa `https://kaeso.example.com/mcp?toolsets=prompts` ([Toolsets](#toolsets)).

### Grok Build

Grok Build behält die Pfade von Cursor: Fügen Sie den Server in `.cursor/mcp.json` eines Projekts hinzu, oder in `~/.cursor/mcp.json` für jedes Projekt. Die Grok Build TUI liest beide Dateien ebenfalls:

```json
{
  "mcpServers": {
    "kaeso": {
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

Grok Build führt den Server in seinen MCP-Einstellungen auf und bittet Sie dort um die Anmeldung. Sie können **Kaeso** auch aus dem Grok Build Marketplace installieren; es fragt nach der Adresse Ihrer Installation als `KAESO_URL`.

### VS Code und GitHub Copilot

Fügen Sie den Server in `.vscode/mcp.json` eines Projekts hinzu, oder wählen Sie in der Konsole **Zu VS Code hinzufügen**:

```json
{
  "servers": {
    "kaeso": {
      "type": "http",
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

VS Code bittet Sie um die Anmeldung, sobald GitHub Copilot den Server im Agentenmodus zum ersten Mal nutzt.

### Gemini CLI

Fügen Sie den Server in `~/.gemini/settings.json` hinzu:

```json
{
  "mcpServers": {
    "kaeso": {
      "httpUrl": "https://kaeso.example.com/mcp"
    }
  }
}
```

Führen Sie dann `/mcp auth kaeso` in Gemini CLI aus. Wie Codex sendet Gemini CLI jedes gelistete Tool mit jedem Modellaufruf; behalten Sie daher die Standardliste ([Toolsets](#toolsets)).

### OpenCode

Fügen Sie den Server in `opencode.json` hinzu:

```json
{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "kaeso": {
      "type": "remote",
      "url": "https://kaeso.example.com/mcp"
    }
  }
}
```

OpenCode meldet sich an, wenn es den Server zum ersten Mal nutzt. Um sich vorher anzumelden, führen Sie `opencode mcp auth kaeso` aus.

### Andere Clients

Jeder MCP-Client, der Streamable HTTP und OAuth 2.1 mit dynamischer Client-Registrierung spricht, verbindet sich auf dieselbe Weise. Ein Client, der seine Tools durchsucht, bevor er sie lädt, verträgt `?toolsets=all`; einer, der jedes Tool mit jedem Aufruf sendet, fährt mit der Standardliste besser ([Toolsets](#toolsets)).

Ein Agent ohne MCP, der Befehle ausführen kann, kann stattdessen den [Befehl `kaeso`](../cli/index.md#einen-coding-agenten-damit-arbeiten-lassen) nutzen.

## Anmeldung

Der Agent meldet sich als öffentlicher OAuth-Client mit PKCE an. Was er darf, entscheiden Sie in der Konsole:

```mermaid
sequenceDiagram
  accTitle: So meldet sich ein Agent an
  accDescr: Der Agent findet die Anmeldung von Kaeso, registriert sich und öffnet Ihren Browser. Sie wählen seine Rechte auf der Zustimmungsseite, und der Agent tauscht den Code, den er zurückbekommt, gegen Tokens.
  participant Agent
  participant Browser
  participant Kaeso
  Agent->>Kaeso: POST /mcp ohne Token
  Kaeso-->>Agent: 401 mit der Adresse der Ressourcen-Metadaten
  Agent->>Kaeso: OAuth-Metadaten lesen
  Agent->>Kaeso: POST /oauth/register
  Kaeso-->>Agent: client_id
  Agent->>Browser: /oauth/authorize mit PKCE-Challenge öffnen
  Browser->>Kaeso: GET /oauth/authorize
  Kaeso-->>Browser: Die Zustimmungsseite der Konsole
  Browser->>Kaeso: Sie wählen Rechte und autorisieren
  Kaeso-->>Browser: Zurück zum Agenten mit einem Code
  Browser->>Agent: code, state und iss
  Agent->>Kaeso: POST /oauth/token mit dem Code-Verifier
  Kaeso-->>Agent: Access- und Refresh-Token
  Agent->>Kaeso: POST /mcp mit dem Access-Token
```

Die Zustimmungsseite liegt unter `https://kaeso.example.com/authorize`, und die Konsole bittet Sie zuerst um die Anmeldung, falls Sie nicht angemeldet sind. Sie zeigt:

- Den Namen des Agenten, wie sein Client ihn registriert hat.
- Die Vorlagen **Observer**, **Builder**, **Operator** und **Vollzugriff**, mit **Builder** ausgewählt, und eine kurze Liste, was die Auswahl erlaubt. Sie umfasst Organisationen, denen Sie später beitreten, sofern Sie das nicht abschalten.
- Dass er arbeitet, bis Sie ihn widerrufen.
- **Anpassen**, das einen Dialog mit dem Namen des Agenten und einem Tab für jede Ebene der Rechte öffnet: **Organisationen**, **Instanz** und **Konto**. Nichts ändert sich, bevor Sie autorisieren.
- Das Konto, mit dem Sie angemeldet sind, und den Host, zu dem Ihr Browser zurückkehrt.

**Autorisieren** schickt Ihren Browser mit einem Code zurück zum Agenten. **Ablehnen** schickt ihn mit `access_denied` zurück. Eine Anmeldeanfrage gilt 15 Minuten, ihr Code 5 Minuten.

## Rechte

Ein Agent handelt für den Benutzer, der ihn autorisiert hat. Bei jeder Anfrage erhält er nur die Rechte, die in allen vier hier enthalten sind:

1. Die Rechte, die Sie ihm gegeben haben.
2. Ihre eigenen Rechte von jetzt. Verlieren Sie ein Recht, verlieren es Ihre Agenten bei ihrer nächsten Anfrage.
3. Die Agenten-Richtlinie der Organisation.
4. Die Agenten-Richtlinie der Instanz.

Die Rechte, die Sie vergeben können, gibt es auf drei Ebenen:

| Ebene | Rechte | Wer sie vergeben kann |
| --- | --- | --- |
| Instanz | `instance.*` | Instanz-Admins, innerhalb der Agenten-Richtlinie der Instanz. Die Instanz-Vorlage ist **Keine**, **Lesen**, **Konfigurieren** oder **Admin** |
| Organisationen | Organisations- und Projektrechte aus dem Katalog der [Rechte](../concepts/rights.md#organisationsrechte) | Jedes Mitglied, innerhalb der Agenten-Richtlinie jeder Organisation |
| Konto | `account.*` | Alle. `account.view` ist immer an |

Unter **Organisationen** haken Sie jede Organisation an, in der der Agent handeln darf. **Auch Organisationen, denen ich später beitrete** gibt Organisationen, denen Sie danach beitreten, dieselbe Auswahl. Organisationen, in denen Sie jetzt Mitglied sind und die Sie nicht anhaken, bleiben ihm verschlossen. Wählen Sie in jeder Organisation ihre Organisationsrechte und entweder **Alle Projekte**, was später erstellte Projekte einschließt, oder einzelne Projekte mit eigenen Rechten.

[Agenten](../concepts/rights.md#agenten) listet, was jede Vorlage enthält, wie die Ebenen zusammenwirken und welche Rechte kein Agent erhält.

### Sensible Rechte

Die Konsole kennzeichnet sensible Rechte mit ⚠. Ein solches Recht zu vergeben, erfordert eine Anmeldung in den letzten 15 Minuten und eine Bestätigung in der Konsole. Danach nutzt der Agent es ohne eigene kürzliche Anmeldung: Sie haben beim Vergeben bestätigt.

### Ihre Anmeldung

Der Agent behält die Anmeldung, aus der Sie ihn autorisiert haben. Eine Organisation, die Single Sign-on oder Zwei-Faktor-Authentifizierung verlangt, lässt den Agenten nur herein, wenn diese Anmeldung die Anforderung erfüllt hat, wie bei Ihrer Sitzung.

### Fehlende Rechte

Braucht ein Tool ein Recht, das der Agent nicht hat, schlägt der Aufruf mit `insufficient_rights` und einem Link für Sie fehl:

```json wrap
{
  "error": {
    "type": "insufficient_rights",
    "right": "limits.manage",
    "message": "This agent doesn't have `limits.manage`; its user can grant it in the console.",
    "approve_url": "https://kaeso.example.com/settings/account/agents/agt_…?add=limits.manage&org=org_…&project=proj_…"
  }
}
```

Der Agent bittet Sie, den Link zu öffnen. Die Konsole bietet genau dieses Recht an, in dieser Organisation und diesem Projekt, und es gelten dieselben Regeln wie auf der Zustimmungsseite. Sobald Sie zustimmen, sagt Kaeso es Clients, die in Protokoll `2026-07-28` auf `notifications/tools/list_changed` hören; andere Clients listen die Tools danach erneut.

## Tools

Jede Operation der Platform API, die ein Agent nutzen kann, ist ein Tool, benannt nach ihrer Methode und Route. Eine Sammlung mit ihrer ID, etwa `projects/{project}`, ist ein Wort, und die Organisation fällt vor einem Projekt weg: `GET /platform/v1/orgs/{org}/usage` ist `get_org_usage`, und `GET /platform/v1/orgs/{org}/projects/{project}/logs/running` ist `get_project_logs_running`. Kein Name ist länger als 48 Zeichen, damit er in die 64 passt, die Modelle nach dem Präfix eines Clients erlauben, etwa `mcp__kaeso__` in Claude Code und Codex oder `mcp_kaeso_` in Gemini CLI. Ein weiteres Tool, `show_usage_stats`, zeigt die Nutzung als interaktive Ansicht; siehe [Interaktive Ansichten](#interaktive-ansichten).

- **Auflistung.** `tools/list` zeigt die Tools der [Toolsets](#toolsets) des Agenten, die er jetzt nutzen kann, in einer seiner Organisationen und Projekte.
- **Argumente.** Ein Tool nimmt die Pfadparameter der Operation, etwa `org` und `project`, ihre Query-Parameter und `body` für den Anfragekörper. Pfadparameter sind Pflicht, und Kaeso lehnt ein Argument ab, das das Tool nicht hat.
- **Schemas.** Jedes Schema im `inputSchema` eines Tools hat genau einen `type`: Ein Feld, das `null` sein darf, ist ein `anyOf` aus seinem Typ und `null`, und ein Wert, der beliebiges JSON sein darf, nennt jeden Typ. So nehmen Clients, die Schemas auf einen Dialekt mit einem Typ je Schema abbilden, etwa die Funktionsdeklarationen von Gemini, jedes Tool so, wie es ist.
- **Ergebnisse.** Ein Tool antwortet mit dem JSON der Platform API als kompakter Text und als `structuredContent`. Ein Tool, dessen Route mit einem JSON-Objekt antwortet, gibt dessen Form als `outputSchema` an; Clients prüfen Ergebnisse daran, und Clients, die Code schreiben, typisieren sie damit. Was die Felder bedeuten, steht in der Beschreibung des Tools, daher lässt das Schema Beschreibungen und Beispiele weg. Eine Antwort über 48.000 Byte wird gekürzt und kommt ohne `structuredContent`, damit sie im Gespräch von Clients bleibt, die längere Ergebnisse in eine Datei verschieben, etwa Claude Code; ein Tool mit `outputSchema` sendet sie als Fehler, da seine Ergebnisse das ganze Objekt tragen müssen. Fordern Sie mit `limit` eine kleinere Seite an.
- **Laufende Anfragen.** `get_project_logs_running` antwortet sofort mit den Anfragen, die gerade laufen, dem ersten Ereignis seines Streams, statt auf das Ende des Streams zu warten. Rufen Sie es erneut auf, um wieder nachzusehen.
- **Modell.** Jedes Tool nimmt `agent_model`, die Modellfamilie, auf der der Agent läuft: `claude`, `gpt`, `gemini`, `gemma`, `grok`, `llama`, `mistral`, `deepseek`, `qwen`, `kimi`, `glm`, `minimax`, `command`, `nova`, `phi`, `granite`, `jamba`, `ernie`, `hunyuan`, `doubao`, `yi`, `nemotron`, `olmo`, `sonar`, `reka` oder `unknown`. Kaeso speichert sie bei jedem Aufruf und zeigt den Namen der Familie neben dem Agenten; jeder andere Wert zählt als `unknown`. Die Konsole zeigt ein Modell nur an, wenn sie die gemeldete Familie erkennt.
- **Hinweise.** Lesende Tools tragen `readOnlyHint`, darunter `post_project_aliases_trace`, das nichts sendet. Tools, die etwas löschen, archivieren, rotieren, widerrufen, deaktivieren, leeren oder ersetzen, die Zwei-Faktor-Authentifizierung zurücksetzen, die Löschung einer Organisation planen oder Protokolle löschen, tragen `destructiveHint`.
- **Bestätigung.** Bevor ein Tool mit `destructiveHint` läuft, fragt Kaeso Sie über den Client, in Protokoll `2026-07-28`, wenn der Client `elicitation` angibt: Der Client zeigt den Namen des Agenten, das Tool und die IDs, auf die es wirkt, und der Aufruf läuft erst, wenn Sie ihn erlauben. Ein abgelehnter Aufruf ändert nichts, und `call_tool` fragt ebenso. Die Antwort gilt nur für diesen Aufruf und 10 Minuten lang. Clients mit älteren Protokollversionen nennen ihre Fähigkeiten nur in `initialize`, daher stehen dort `destructiveHint` und die eigene Freigabe des Clients vor einem solchen Aufruf.
- **Anweisungen.** Der Server weist den Agenten an, zuerst seine Organisationen mit `get_me_memberships` aufzulisten und `show_usage_stats` aufzurufen, wenn Sie eine Kennzahl sehen möchten, und beschreibt, wie er die Nutzung vom Groben zum Feinen analysiert: die Tage mit Nutzung (`get_org_usage_span`), die Nutzung nach Zeitraum oder nach Modell, Anbieter, Schlüssel, Mitglied, Route oder Projekt, deren Filter den `key` jeder Gruppe nehmen (`get_org_usage`), Anfragen und Latenz pro Minute oder Stunde (`get_org_usage_timeline`) und die einzelnen Anfragen hinter einer Spitze (`get_project_logs`). Es listet nur die Organisationen und Projekte, die der Agent öffnen kann, ebenso die Rechte eines Mitglieds in `get_org_member_rights`.

Für diese Aktionen hat kein Agent ein Tool. Erledigen Sie sie in der Konsole:

- Ihre Agenten und ihre Rechte sowie die Zustimmungsseite.
- Ihre Sitzungen, E-Mail-Adresse, Ihr Passwort, die Zwei-Faktor-Authentifizierung, Wiederherstellungscodes und Verknüpfungen mit Single Sign-on, eine Organisation erstellen und Ihr Konto löschen.
- Jemanden zum Instanz-Admin machen, Single Sign-on für Instanz-Admins, die Agenten-Richtlinie der Instanz und einen Benutzer oder eine Organisation sofort löschen.
- Die Agenten-Richtlinie einer Organisation und eine Organisation für einen Agenten schließen.
- Das Single Sign-on einer Organisation: seine Verbindung, die Prüfung seiner Domains, Gruppenregeln und Pflicht sowie das SCIM-Token.
- Die Inhaberschaft einer Organisation übertragen und die Tools eines Projekts aufrufen, was ein MCP-Client über das [Portal](mcp-portal.md) des Projekts tut.
- Webhooks hinzufügen, ändern, testen und löschen und ihr Signaturgeheimnis ersetzen. Das kann auch ein [Plattform-Schlüssel](platform-api.md#authentifizierung).
- Plattform-Schlüssel erstellen oder rotieren, Schlüssel mit Plattformzugriff erstellen und der Playground.

Ein Agent kann API-Schlüssel, die Modelle aufrufen, nur in Projekten erstellen, in denen er `api.request` hat.

## Toolsets

Clients senden die Beschreibung jedes gelisteten Tools mit jedem Modellaufruf, daher beginnt die Liste eines Agenten klein: Mit allen Kaeso-Tools kostet ein Aufruf Codex etwa 200.000 Token und Gemini CLI etwa 300.000. Die übrigen Tools bleiben einen Aufruf entfernt.

- **Kern.** Jeder Agent listet die Kern-Tools: seine Organisationen und Projekte, die Nutzung, das Anfrageprotokoll und die laufenden Anfragen sowie die Modelle, Aliase und Schlüssel eines Projekts, dazu `show_usage_stats` und die vier Tools unten.
- **Den Rest finden.** `search_tools` findet Tools nach den Wörtern in ihren Namen, Titeln und Beschreibungen unter allen Tools, die der Agent nutzen darf, gelistet oder nicht, und `describe_tools` liefert ihre Beschreibungen und Argumente. `call_tool` ruft jedes davon beim Namen auf, mit denselben Rechten und demselben Ergebnis wie ein direkter Aufruf. Die Anweisungen des Servers bitten den Agenten, dort zu suchen, bevor er entscheidet, dass Kaeso für etwas kein Tool hat.
- **Ein Toolset einschalten.** `enable_toolsets` fügt der Liste des Agenten ganze Toolsets hinzu. Sie bleiben für diesen Agenten eingeschaltet, in jeder Sitzung seines Clients, bis Sie ihn widerrufen. Clients, die `notifications/tools/list_changed` folgen, zeigen die neuen Tools sofort: Kaeso sendet die Benachrichtigung in der Antwort auf `enable_toolsets`, wenn der Client einen Event-Stream annimmt, und in Protokoll `2026-07-28` über `subscriptions/listen`. Andere Clients zeigen sie, wenn sie die Tools erneut listen, und erreichen sie bis dahin über `call_tool`.
- **In der Adresse.** Hängen Sie `?toolsets=` mit Toolset-Namen an, durch Kommas getrennt, um sie von Anfang an zu listen, oder `?toolsets=all` für alle Tools: `https://kaeso.example.com/mcp?toolsets=prompts,evals`. Einen Namen, den Kaeso nicht kennt, lässt es weg.
- **Aufrufe beim Namen.** Ein Client, der ein Tool beim Namen aufruft, etwa ein Skript mit einem MCP-SDK, erreicht jedes Tool, das der Agent nutzen darf, gelistet oder nicht.

| Toolset | Tools für |
| --- | --- |
| `core` | Organisationen und Projekte, Nutzung, das Anfrageprotokoll und die laufenden Anfragen sowie die Modelle, Aliase und Schlüssel eines Projekts; immer gelistet |
| `logs` | Wie es gerade steht und was auf jemanden wartet, Nutzung nach ihren größten Gruppen und das Anfrageprotokoll im Detail: Fehler, Client-Sitzungen, Exporte, Tool-Aufrufe, Feedback, Protokolleinstellungen und Löschungen |
| `models` | Die Modelle und Modelllinien eines Projekts, die Preise, die es für sie zahlt, der Modellkatalog, Abkündigungen und Lebenszyklus |
| `aliases` | Alias-Routen: anlegen, ändern, löschen und nachverfolgen |
| `keys` | API-Schlüssel, Dienstkonten, Quellen, Schlüsselrichtlinien und Plattform-Schlüssel |
| `limits` | Limits und Budgets von Organisationen und Projekten sowie die Suchen, auf die Kaeso eine Websuche ohne Obergrenze begrenzt |
| `guardrails` | Guardrails und die Projekte, die sie prüfen |
| `caching` | Der Antwort-Cache und gespeicherte Antworten |
| `prompts` | Die Prompt-Bibliothek: Prompts, Versionen, Labels und Nutzung |
| `evals` | Datensätze und Evals |
| `mcp` | MCP-Server, ihre Tools sowie das MCP-Portal und der Tool-Zugriff eines Projekts |
| `members` | Mitglieder, Einladungen, Gruppen, Rollen, Rechte und Agenten von Organisationen und Projekten |
| `providers` | Anbieterschlüssel und eigene Anbieter |
| `settings` | Einstellungen von Organisation, Projekt und Konto: Sicherheit, Webhooks, geteilte Links, Audit-Logs, Avatare, Archivieren |
| `instance` | Die Instanz, für Instanz-Admins: Benutzer, Organisationen, Einstellungen, Audit-Log und Updates |

## Interaktive Ansichten

In einem Client, der [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview) unterstützt, etwa Claude im Web und in der Desktop-App, öffnet die Frage, wie viel Sie diese Woche ausgegeben haben, Kaesos Nutzungsansicht im Gespräch, oder daneben, wo der Client eine Seitenleiste hat. Die Ansicht zeigt die Summen des Zeitraums, ein Diagramm und die wichtigsten Modelle, Anbieter oder Schlüssel, mit dem Kaeso-Schriftzug und **In Kaeso öffnen**, das dieselbe Seite in der Konsole öffnet.

Das Tool dahinter ist `show_usage_stats`. Jedes Argument ist optional:

| Argument | Werte | Standard |
| --- | --- | --- |
| `metric` | `requests`, `tokens`, `cost`, `latency` oder `errors`: was das Diagramm zeigt | `requests` |
| `range` | `24h`, `7d` oder `30d`, jeweils bis jetzt | `7d` |
| `group_by` | `model`, `provider` oder `key`: wonach aufgeschlüsselt wird | `model` |
| `org` | Die Organisation; nötig, wenn Sie zu mehreren gehören | Ihre einzige Organisation |
| `project` | Ein Projekt der Organisation statt aller | Alle Projekte |

- **Daten.** Das Tool liest dieselbe Nutzung wie die Übersicht der Konsole: die tägliche Nutzung für 7 und 30 Tage und das Anfrageprotokoll pro Stunde für 24 Stunden und für die Latenz. Die Latenz ist das 95. Perzentil der langsamsten Stunde und das 50. Perzentil der mittleren Stunde.
- **Rechte.** Es braucht `usage.org.view` für eine Organisation oder `usage.view` für ein Projekt und zeigt Kosten nur mit `costs.org.view` oder `costs.view`. Ohne das Recht schlägt der Aufruf mit `insufficient_rights` und seinem Freigabelink fehl, den die Ansicht mit **In Kaeso freigeben** zeigt.
- **Bedienung.** Wählen Sie in der Ansicht eine Kennzahl, einen Zeitraum oder eine Aufschlüsselung, ruft sie das Tool über den Client erneut auf, mit den Rechten des Agenten. Die Ansicht ist auf Englisch, Deutsch oder vereinfachtem Chinesisch, je nach Sprache des Clients, und folgt seinem hellen oder dunklen Design.
- **Ohne MCP Apps.** Ein Client, der keine Ansichten zeigt, etwa Claude Code, erhält eine kurze Zusammenfassung als Text und dieselben Daten als `structuredContent`.

Das Tool verknüpft seine Ansicht mit `_meta.ui.resourceUri`, und die Ansicht ist die Ressource `ui://kaeso/stats` vom Typ `text/html;profile=mcp-app`, aus `resources/read`. Die Capabilities von `initialize` und `server/discover` deklarieren MCP Apps als die Erweiterung `io.modelcontextprotocol/ui`. Die Ansicht ist ein einziges HTML-Dokument, das das Gateway in seiner Binärdatei mitbringt: Sie lädt nichts von anderswo, enthält kein Token und verlangt die strengste Richtlinie, die die Erweiterung erlaubt, ohne fremde Verbindungen, Skripte, Stile, Schriften, Bilder oder Frames. Ihre eigene `Content-Security-Policy` erlaubt nur ihr eines eingebettetes Skript, sodass nichts `eval` ausführen kann. Die Ansicht schreibt jeden Wert aus Kaeso als Text.

## Protokoll, Tokens und Richtlinien

Client-Entwickler und Administratoren finden den Rest unter [MCP-Protokoll, Tokens und Richtlinien](mcp-protocol.md): Transport, Versionen und Fehler, die Zugriffs- und Aktualisierungstokens und die OAuth-Endpunkte, die Richtlinien, die jeden Agenten begrenzen, was Kaeso von den Aufrufen und Änderungen eines Agenten aufzeichnet, und die Routen der Platform API, die Agenten verwalten.
