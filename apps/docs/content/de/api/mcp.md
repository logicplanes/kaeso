---
title: MCP-Server
description: Coding-Agenten mit Ihrer Installation verbinden, festlegen, was sie dürfen, und Tools und Anmeldung des MCP-Servers nachschlagen.
order: 10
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

**Konto** › **Agenten** in der Konsole zeigt die MCP-Adresse Ihrer Installation neben den Zeichen von Claude, Grok Build (früher Cursor) und GitHub Copilot. Jedes öffnet die Schritte für diesen Client, mit der Adresse Ihrer Installation: **Zu Claude hinzufügen** sowie Befehl und Plugin für Claude Code, **Zu Grok Build hinzufügen** und **Zu VS Code hinzufügen** für GitHub Copilot.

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
- **Frühere Namen.** Der frühere Name eines Tools, seine Operation-ID in Snake Case wie `get_orgs_org_usage`, ist veraltet: Er ruft das Tool bis zum nächsten Minor-Release weiterhin auf, aber Tool-Listen zeigen nur den neuen Namen, und die Aktivität des Agenten verzeichnet ihn.
- **Argumente.** Ein Tool nimmt die Pfadparameter der Operation, etwa `org` und `project`, ihre Query-Parameter und `body` für den Anfragekörper. Pfadparameter sind Pflicht, und Kaeso lehnt ein Argument ab, das das Tool nicht hat.
- **Schemas.** Jedes Schema im `inputSchema` eines Tools hat genau einen `type`: Ein Feld, das `null` sein darf, ist ein `anyOf` aus seinem Typ und `null`, und ein Wert, der beliebiges JSON sein darf, nennt jeden Typ. So nehmen Clients, die Schemas auf einen Dialekt mit einem Typ je Schema abbilden, etwa die Funktionsdeklarationen von Gemini, jedes Tool so, wie es ist.
- **Ergebnisse.** Ein Tool antwortet mit dem JSON der Platform API als kompakter Text und als `structuredContent`. Ein Tool, dessen Route mit einem JSON-Objekt antwortet, gibt dessen Form als `outputSchema` an; Clients prüfen Ergebnisse daran, und Clients, die Code schreiben, typisieren sie damit. Was die Felder bedeuten, steht in der Beschreibung des Tools, daher lässt das Schema Beschreibungen und Beispiele weg. Eine Antwort über 48.000 Byte wird gekürzt und kommt ohne `structuredContent`, damit sie im Gespräch von Clients bleibt, die längere Ergebnisse in eine Datei verschieben, etwa Claude Code; ein Tool mit `outputSchema` sendet sie als Fehler, da seine Ergebnisse das ganze Objekt tragen müssen. Fordern Sie mit `limit` eine kleinere Seite an.
- **Laufende Anfragen.** `get_project_logs_running` antwortet sofort mit den Anfragen, die gerade laufen, dem ersten Ereignis seines Streams, statt auf das Ende des Streams zu warten. Rufen Sie es erneut auf, um wieder nachzusehen.
- **Modell.** Jedes Tool nimmt `agent_model`, die Modellfamilie, auf der der Agent läuft: `claude`, `gpt`, `gemini`, `gemma`, `grok`, `llama`, `mistral`, `deepseek`, `qwen`, `kimi`, `glm`, `minimax`, `command`, `nova`, `phi`, `granite`, `jamba`, `ernie`, `hunyuan`, `doubao`, `yi`, `nemotron`, `olmo`, `sonar`, `reka` oder `unknown`. Kaeso speichert sie bei jedem Aufruf und zeigt den Namen der Familie neben dem Agenten; jeder andere Wert zählt als `unknown`. Bis zu seinem ersten Aufruf erscheint ein Agent als `unknown`.
- **Hinweise.** Lesende Tools tragen `readOnlyHint`, darunter `post_project_aliases_trace`, das nichts sendet. Tools, die etwas löschen, archivieren, rotieren, widerrufen, deaktivieren, leeren oder ersetzen, die Zwei-Faktor-Authentifizierung zurücksetzen, die Löschung einer Organisation planen, Protokolle löschen oder die Inhaberschaft übertragen, tragen `destructiveHint`.
- **Bestätigung.** Bevor ein Tool mit `destructiveHint` läuft, fragt Kaeso Sie über den Client, in Protokoll `2026-07-28`, wenn der Client `elicitation` angibt: Der Client zeigt den Namen des Agenten, das Tool und die IDs, auf die es wirkt, und der Aufruf läuft erst, wenn Sie ihn erlauben. Ein abgelehnter Aufruf ändert nichts, und `call_tool` fragt ebenso. Die Antwort gilt nur für diesen Aufruf und 10 Minuten lang. Clients mit älteren Protokollversionen nennen ihre Fähigkeiten nur in `initialize`, daher stehen dort `destructiveHint` und die eigene Freigabe des Clients vor einem solchen Aufruf.
- **Anweisungen.** Der Server weist den Agenten an, zuerst seine Organisationen mit `get_me_memberships` aufzulisten und `show_usage_stats` aufzurufen, wenn Sie eine Kennzahl sehen möchten, und beschreibt, wie er die Nutzung vom Groben zum Feinen analysiert: die Tage mit Nutzung (`get_org_usage_span`), die Nutzung nach Zeitraum oder nach Modell, Anbieter, Schlüssel, Mitglied, Route oder Projekt, deren Filter den `key` jeder Gruppe nehmen (`get_org_usage`), Anfragen und Latenz pro Minute oder Stunde (`get_org_usage_timeline`) und die einzelnen Anfragen hinter einer Spitze (`get_project_logs`). Es listet nur die Organisationen und Projekte, die der Agent öffnen kann, ebenso die Rechte eines Mitglieds in `get_org_member_rights`.

Diese Aktionen brauchen eine Konsolensitzung, daher hat kein Agent ein Tool dafür:

- Ihre Agenten und ihre Rechte sowie die Zustimmungsseite.
- Ihre Sitzungen, E-Mail-Adresse, Ihr Passwort, die Zwei-Faktor-Authentifizierung, Wiederherstellungscodes und Verknüpfungen mit Single Sign-on, eine Organisation erstellen und Ihr Konto löschen.
- Jemanden zum Instanz-Admin machen, Single Sign-on für Instanz-Admins, die Agenten-Richtlinie der Instanz und einen Benutzer oder eine Organisation sofort löschen.
- Die Agenten-Richtlinie einer Organisation und eine Organisation für einen Agenten schließen.
- Das Single Sign-on einer Organisation: seine Verbindung, die Prüfung seiner Domains, Gruppenregeln und Pflicht sowie das SCIM-Token.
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
| `logs` | Das Anfrageprotokoll im Detail: Fehler, Client-Sitzungen, Exporte, Tool-Aufrufe, Feedback, Protokolleinstellungen und Löschungen |
| `models` | Die Modelle und Modelllinien eines Projekts, der Modellkatalog, Abkündigungen und Lebenszyklus |
| `aliases` | Alias-Routen: anlegen, ändern, löschen und nachverfolgen |
| `keys` | API-Schlüssel, Dienstkonten, Quellen, Schlüsselrichtlinien und Plattform-Schlüssel |
| `limits` | Limits und Budgets von Organisationen und Projekten |
| `guardrails` | Guardrails und die Projekte, die sie prüfen |
| `caching` | Der Antwort-Cache und gespeicherte Antworten |
| `prompts` | Die Prompt-Bibliothek: Prompts, Versionen, Labels und Nutzung |
| `evals` | Datensätze und Evals |
| `mcp` | MCP-Server, ihre Tools sowie das MCP-Portal und der Tool-Zugriff eines Projekts |
| `members` | Mitglieder, Einladungen, Rollen, Rechte und Agenten von Organisationen und Projekten |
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

## Protokoll

| Thema | Regel |
| --- | --- |
| Adresse | `POST https://kaeso.example.com/mcp` |
| Transport | Streamable HTTP mit einer JSON-RPC-Nachricht pro Anfrage, beantwortet mit JSON. `enable_toolsets` antwortet mit einem Event-Stream, der zuerst `notifications/tools/list_changed` trägt, wenn es die Liste geändert hat und der Client `text/event-stream` annimmt. In `2026-07-28` antwortet `subscriptions/listen` mit einem Stream von `notifications/tools/list_changed` für den Agenten, der nach 30 Minuten endet. `GET` und `DELETE` erhalten 405 mit `Allow: POST` |
| Protokollversionen | `2026-07-28`, `2025-11-25`, `2025-06-18` und `2025-03-26`. Version `2026-07-28` ist zustandslos: Senden Sie bei jeder Anfrage `MCP-Protocol-Version`, `Mcp-Method` und bei `tools/call` und `resources/read` auch `Mcp-Name`, und tragen Sie die Version in `_meta` ein. Ältere Versionen beginnen mit `initialize`, das die Version des Clients erhält, wenn Kaeso sie spricht, sonst `2025-11-25`. In `2026-07-28` nennt jedes Ergebnis den Server in `_meta` als `io.modelcontextprotocol/serverInfo` |
| Methoden | `server/discover`, `initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/templates/list`, `resources/read` und, in `2026-07-28`, `subscriptions/listen`. Benachrichtigungen erhalten 202 |
| Authentifizierung | `Authorization: Bearer kso_at_…` |
| `Origin` | Optional. Wenn gesendet, muss es der Origin Ihrer Installation oder einer aus `KAESO_CORS_ALLOWED_ORIGINS` sein |
| Body | Höchstens `KAESO_BODY_LIMITS_PLATFORM_API`, standardmäßig 1 MiB |

## Fehler

| Status | Wann |
| --- | --- |
| 400 | Der Body ist kein JSON (`-32700`) oder enthält einen Batch (`-32600`), `MCP-Protocol-Version` nennt eine Version, die Kaeso nicht spricht (`-32022`, mit den Versionen, die es spricht, in `data.supported`), oder ein Header passt nicht zur Anfrage (`-32020`). |
| 404 | Eine unbekannte Methode in Version `2026-07-28` (`-32601`). |
| 401 | Kein Token oder eines, das beendet ist. `WWW-Authenticate` enthält `Bearer resource_metadata="https://kaeso.example.com/.well-known/oauth-protected-resource/mcp"`, bei einem beendeten Token mit `error="invalid_token"`. |
| 403 | Die Installation lässt keine Agenten zu, oder `Origin` nennt eine andere Website. |
| 405 | `GET` oder `DELETE` auf `/mcp`. |
| 413 | Der Body ist zu groß. |
| 429 | Von Ihrer Adresse kamen zu viele unbekannte Tokens ([Drosselung von API-Schlüsseln](../self-hosting/configuration.md#drosselung-von-api-schlüsseln)). `Retry-After` sagt, wann Sie es erneut versuchen können. |
| 503 | Kaeso erreicht seine Datenbank nicht. |

In älteren Versionen erhält eine unbekannte Methode den JSON-RPC-Fehler `-32601` mit Status 200, ein unbekanntes Tool `-32602`. Eine unbekannte Ressource erhält `-32002`, in Version `2026-07-28` `-32602`. Ein fehlgeschlagener Tool-Aufruf antwortet 200 mit `isError: true` und dem Text `<type>: <message>`. Der Typ ist der [Fehlertyp](platform-api.md#fehler) der Platform API oder `insufficient_rights` für ein [fehlendes Recht](#fehlende-rechte).

## Tokens

| Token | Beginnt mit | Gilt |
| --- | --- | --- |
| Access-Token | `kso_at_` | 1 Stunde |
| Refresh-Token | `kso_rt_` | Bis der Agent widerrufen wird oder 90 Tage ungenutzt bleibt. Jede Nutzung ersetzt es durch ein neues |
| Autorisierungscode | `kso_ac_` | 5 Minuten und eine Nutzung |

Wird ein Refresh-Token oder ein Code ein zweites Mal genutzt, endet diese ganze Anmeldung, denn eines davon muss abgeflossen sein. Jedes Token daraus hört auf zu funktionieren, und der Agent muss neu verbunden werden.

Ein Agent arbeitet, bis Sie ihn widerrufen oder bis er 90 Tage ohne Anfrage bleibt. Auch das Deaktivieren seines Benutzers stoppt ihn, ebenso das Abschalten von Agenten für die Installation. Alles, was jede Sitzung seines Benutzers beendet, widerruft ihn ebenfalls: das Zurücksetzen des Passworts oder der Zwei-Faktor-Authentifizierung und das Beenden der Sitzungen durch einen Instanzadmin. Ebenso alles, was die Sitzung, in der er freigegeben wurde, beendet, weil diese Anmeldung nicht mehr gilt: das Ersetzen oder Trennen des Identitätsanbieters, der sie angemeldet hat, das Trennen des Kontos von diesem Anbieter, das Entfernen des Kontos aus der Organisation dieses Anbieters per SCIM oder das Verlangen von Single Sign-on für das Konto, wenn er nach einem Passwort oder einem Anmeldelink freigegeben wurde. Clients, die mit dem Portal eines Projekts verbunden sind, enden auf dieselbe Weise.

## OAuth-Endpunkte

Kaeso ist sein eigener Autorisierungsserver. Sein Issuer ist die öffentliche URL der Installation, etwa `https://kaeso.example.com` ([`KAESO_PUBLIC_URL`](../self-hosting/configuration.md#adressen)).

| Endpunkt | Tut |
| --- | --- |
| `GET /.well-known/oauth-protected-resource/mcp` | Die Ressourcen-Metadaten: die Adresse von `/mcp`, Kaeso als Autorisierungsserver und der Scope `kaeso`. Auch unter `/.well-known/oauth-protected-resource` |
| `GET /.well-known/oauth-protected-resource/mcp/{project}` | Das MCP-Portal eines Projekts als eigene Ressource, `/mcp/proj_…`, mit dem Scope `tools` |
| `GET /.well-known/oauth-authorization-server` | Die Metadaten des Autorisierungsservers: die Endpunkte unten, `S256` als einzige PKCE-Methode, nur öffentliche Clients (`none`), Client-ID-Metadatendokumente und `iss` in jeder Weiterleitung (RFC 9207) |
| `POST /oauth/register` | Registriert einen Client (RFC 7591) mit 1 bis 10 Weiterleitungs-URIs und antwortet mit seiner `client_id` (`cli_…`). Eine Weiterleitungs-URI nutzt HTTPS, eine Loopback-Adresse mit beliebigem Port oder ein privates Schema |
| `GET /oauth/authorize` | Nimmt `response_type=code`, `client_id`, `redirect_uri`, `state` und `code_challenge` mit `code_challenge_method=S256`. `resource` ist, wenn gesendet, die Adresse von `/mcp` mit `scope` `kaeso` oder das Portal eines Projekts mit `scope` `tools`, und `state` hat höchstens 2.000 Zeichen. Eine abgelehnte Anfrage geht mit `error` an eine Loopback-Weiterleitungs-URI oder eine mit privatem Schema zurück, sobald jemand einen Agenten dieses Clients autorisiert hat. Vorher und bei einer HTTPS-URI zeigt stattdessen die Konsole den Fehler |
| `POST /oauth/token` | Formularkodiert. `grant_type=authorization_code` mit `code`, `client_id`, `code_verifier` und, wie OAuth 2.0 es verlangt, `redirect_uri`, das dann das autorisierte sein muss (Clients nach OAuth 2.1 lassen es weg); oder `grant_type=refresh_token` mit `refresh_token` und `client_id` |
| `POST /oauth/revoke` | Formularkodiertes `token`. Beendet die Anmeldung, zu der das Token gehört, und antwortet 200 auch für ein unbekanntes Token |

Eine Loopback-Weiterleitungs-URI darf ihren Port bei jeder Anmeldung ändern, wie RFC 8252 es erlaubt. Host und Pfad müssen wie registriert bleiben.

Statt sich zu registrieren, kann ein Client die HTTPS-Adresse seines Client-ID-Metadatendokuments als `client_id` nutzen, wie claude.ai es tut. Kaeso lädt das Dokument, höchstens 5 KiB, nur von einer öffentlichen Adresse, welche Netze `mcp_servers.allowed_networks` auch öffnet, und behält es 10 Minuten. Das Dokument muss diese Adresse als `client_id` nennen, seine Weiterleitungs-URIs auflisten und keine Client-Authentifizierung verlangen; die Zustimmungsseite zeigt den Host, von dem es stammt.

Ein Agent behält seine `client_id` über Neustarts hinweg, aber Kaeso löscht Registrierungen, aus denen nie eine Anmeldung wurde, und eine neue Datenbank hat keine. Meldet sich ein Agent mit einer `client_id` an, die Kaeso nicht kennt, und mit einer Loopback-Weiterleitungs-URI, registriert Kaeso ihn unter dieser ID erneut als „MCP client“, und die Anmeldung geht weiter. Auf der Zustimmungsseite können Sie ihn umbenennen. Bei jeder anderen Weiterleitungs-URI sagt die Konsole, dass sie den Agenten nicht kennt.

Jeder kann einen Client registrieren und eine Anmeldung öffnen, deshalb begrenzt Kaeso beides. Jede Adresse darf 20 Clients pro Stunde registrieren und alle 15 Minuten 30 Anmeldungen öffnen sowie 120 Token- und 30 Widerrufsanfragen senden. Darüber hinaus antwortet der Endpunkt mit 429, `temporarily_unavailable` und `Retry-After`, und `/oauth/authorize` öffnet die Konsole, die Sie warten lässt. Kaeso behält höchstens 1.000 Registrierungen ohne Anmeldung, die ältesten fallen zuerst weg, und von jedem Client die 20 neuesten Anmeldeanfragen. Unbekannte Access-Tokens zählen zur [Drosselung von API-Schlüsseln](../self-hosting/configuration.md#drosselung-von-api-schlüsseln).

## Richtlinien

Zwei Richtlinien begrenzen jeden Agenten, und kein Agent kann sie ändern:

| Richtlinie | Einstellungen | Standard | Geändert von |
| --- | --- | --- | --- |
| Die der Instanz | Ob sich Agenten überhaupt anmelden dürfen, und das Höchste, was Agenten von Instanz-Admins auf der Instanz haben dürfen | An, **Konfigurieren** | Einem Instanz-Admin ([Instanzverwaltung](../console/instance-administration.md#agenten-zulassen)) |
| Die einer Organisation | Ob die Agenten von Mitgliedern in ihr handeln dürfen, und das Höchste, was sie dort haben dürfen | An, **Vollzugriff** | Einem Mitglied mit **Rollen zuweisen** ([Organisationen und Projekte](../console/organizations-and-projects.md#agenten-von-mitgliedern-zulassen)) |

Eine engere Richtlinie gilt für jeden Agenten ab seiner nächsten Anfrage. Sind Agenten für die Installation abgeschaltet, erhält jeder Agent 403. Sind sie für eine Organisation abgeschaltet, erhalten Agenten dort 403 und arbeiten anderswo weiter.

Die [erlaubten Netzwerke](../console/api-keys.md#erlaubte-netzwerke) einer Organisation und eines Projekts gelten auch für Agenten: In einer Organisation oder einem Projekt mit Liste kommt der Aufruf eines Agenten nur von einer Adresse innerhalb der Liste durch und erhält sonst 403 `permission_denied`, der die Adresse nennt. Die anderen Organisationen des Agenten sind davon nicht betroffen.

## Aktivität und Audit

Kaeso bewahrt jeden Tool-Aufruf eines Agenten 90 Tage auf: das Tool, sein Ziel, das Ergebnis, die Zeit und die IP-Adresse. Sie lesen ihn auf der Seite des Agenten unter **Konto** › **Agenten** ([Agenten verwalten](../console/account.md#agenten-verwalten)).

Eine Änderung durch einen Agenten landet wie jede andere im Audit-Log, mit der Akteursart `agent`. `actor.id` ist der Benutzer, für den er handelt, und `actor.agent` nennt ihn mit `id`, `name` und `model`. `by_agents=true` listet nur Änderungen durch Agenten, im Audit-Log der Instanz, einer Organisation und eines Projekts.

| Aktion | Verzeichnet, wenn |
| --- | --- |
| `agent.authorize` | Sie einen Agenten autorisieren |
| `agent.update` | Sie einen Agenten umbenennen |
| `agent.rights_update` | Sie die Rechte eines Agenten ändern |
| `agent.revoke` | Sie einen Agenten widerrufen |
| `agent.org_access_revoke` | Ein Admin der Organisation sie für einen Agenten schließt |
| `instance.agents_policy` | Ein Instanz-Admin die Agenten-Richtlinie der Instanz ändert |
| `security.agents_policy` | Eine Organisation ihre Agenten-Richtlinie ändert |

## Routen der Platform API

Die Konsole verwaltet Agenten über diese Routen, in [`openapi.json`](platform-api.md#openapi-dokument) mit `agents` getaggt. Routen unter `me` brauchen eine Konsolensitzung.

| Route | Zugriff | Tut |
| --- | --- | --- |
| `GET me/agents`, `GET me/agents/{agent}` | Sitzung | Ihre Agenten, die neuesten zuerst, mit Modellfamilie, Client, Rechten (`grant`, in den für diese Sitzung offenen Organisationen und Bereichen), Erstellung und letzter Nutzung |
| `PATCH me/agents/{agent}` | Sitzung | Ändert `name` |
| `PUT me/agents/{agent}/rights` | Sitzung | Ersetzt die Rechte des Agenten in den für diese Sitzung offenen Organisationen und Bereichen; geschlossene behalten, was er hatte. Ein sensibles Recht zu geben, das er nicht hatte, erfordert eine [kürzliche Anmeldung](platform-api.md#kürzliche-anmeldung) |
| `DELETE me/agents/{agent}` | Sitzung | Widerruft den Agenten. Seine Tokens hören sofort auf zu funktionieren |
| `GET me/agents/{agent}/activity` | Sitzung | Seine Tool-Aufrufe, die neuesten zuerst, mit IDs außerhalb der für diese Sitzung offenen Organisationen und Bereiche als `null` |
| `GET me/agents/catalogue` | Sitzung | Jedes Recht, das ein Agent erhalten kann, nach Ebene, die Vorlagen und ihre Obergrenzen, die Instanz-Vorlagen, die Rechte, die kein Agent erhält, und die Modellfamilien |
| `GET me/agents/grantable` | Sitzung | Was diese Sitzung einem Agenten jetzt geben könnte, in jeder offenen Organisation und jedem Projekt |
| `POST me/agent-requests/view`, `…/approve`, `…/deny` | Sitzung | Die Zustimmungsseite. Jede nimmt den `request` aus `#request=` der Seite |
| `GET orgs/{org}/agents` | `members.view` | Die Agenten von Mitgliedern, die in der Organisation handeln dürfen |
| `DELETE orgs/{org}/agents/{agent}` | `members.rights.update`, Sitzung | Schließt die Organisation für den Agenten. Sein Mitglied kann sie wieder öffnen |
| `GET orgs/{org}/security/agents` | `org.view` | Die Agenten-Richtlinie der Organisation, `{"allowed": true, "max": "full"}` |
| `PUT orgs/{org}/security/agents` | `members.rights.update`, Sitzung | Setzt sie. `max` ist `observer`, `builder`, `operator` oder `full` |
| `GET instance/settings/agents` | `instance.system.view` | Die Agenten-Richtlinie der Instanz, `{"allowed": true, "max": "configure"}` |
| `PUT instance/settings/agents` | Instanz-Admin, Sitzung | Setzt sie. `max` ist `none`, `read`, `configure` oder `admin` |

Die Rechte eines Agenten sind ein `grant`, in jeder Route gleich, die sie liest oder setzt:

```json
{
  "preset": "builder",
  "customized": false,
  "instance": [],
  "account": ["account.view", "account.keys.view"],
  "orgs": [
    {
      "org": "org_…",
      "included": true,
      "rights": ["org.view", "usage.org.view"],
      "projects": {
        "all": true,
        "rights": ["project.view", "models.view"],
        "selected": []
      }
    }
  ],
  "future_orgs": null
}
```

- `orgs` hat einen Eintrag pro Organisation des Benutzers. Eine ausgelassene Organisation oder eine mit `"included": false` ist dem Agenten verschlossen.
- Mit `"all": false` listet `selected` Projekte als `{"project": "proj_…", "rights": […]}`, und andere Projekte bleiben verschlossen.
- `future_orgs` ist `null` oder `{"rights": […], "project_rights": […]}` für Organisationen, denen der Benutzer später beitritt. Antworten führen eine so erreichte Organisation als eingeschlossen, mit diesen Rechten, soweit der Benutzer und die Richtlinie der Organisation sie erlauben; wer sie so zurückspeichert, lässt sie offen.
- `customized` sagt, ob Rechte nach der Wahl der Vorlage geändert wurden. Die Konsole zeigt dann die Vorlage, von der sie ausgingen.
