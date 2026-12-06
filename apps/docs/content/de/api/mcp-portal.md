---
title: MCP-Portal-API
description: Nutzen Sie Tools und Prompts eines Projekts über MCP, und schlagen Sie Anmeldung, Versionen und Fehler des Portals nach.
order: 18
---

Das MCP-Portal jedes Projekts antwortet unter `/mcp/<Projekt-ID>` auf der Domain Ihrer Installation. Jeder MCP-Client ruft es mit einem API-Schlüssel mit der Fähigkeit **Tools** auf oder meldet sich als Person mit OAuth an. Diese Beispiele listen die Tools des Projekts, mit dem Schlüssel in `KAESO_API_KEY` und der ID des Projekts in `KAESO_PROJECT`:

```bash tab="curl"
curl "https://kaeso.example.com/mcp/$KAESO_PROJECT" \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -H "MCP-Protocol-Version: 2025-11-25" \
  -d '{"jsonrpc": "2.0", "id": 1, "method": "tools/list"}'
```

```python tab="Python"
import asyncio
import os

from mcp import ClientSession
from mcp.client.streamable_http import streamablehttp_client

URL = f"https://kaeso.example.com/mcp/{os.environ['KAESO_PROJECT']}"


async def main():
    headers = {"Authorization": f"Bearer {os.environ['KAESO_API_KEY']}"}
    async with streamablehttp_client(URL, headers=headers) as (read, write, _):
        async with ClientSession(read, write) as session:
            await session.initialize()
            listed = await session.list_tools()
            print([tool.name for tool in listed.tools])


asyncio.run(main())
```

```ts tab="TypeScript"
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StreamableHTTPClientTransport } from "@modelcontextprotocol/sdk/client/streamableHttp.js";

const url = new URL(`https://kaeso.example.com/mcp/${process.env.KAESO_PROJECT}`);
const transport = new StreamableHTTPClientTransport(url, {
  requestInit: { headers: { Authorization: `Bearer ${process.env.KAESO_API_KEY}` } },
});
const client = new Client({ name: "my-agent", version: "1.0.0" });
await client.connect(transport);
const { tools } = await client.listTools();
console.log(tools.map((tool) => tool.name));
```

## Anmeldung

| Aufrufer | So meldet er sich an |
| --- | --- |
| Ihre eigene App oder Ihr Agent | Ein API-Schlüssel des Projekts mit der Fähigkeit **Tools**, als `Authorization: Bearer sk-kso-…` |
| Ein Client wie claude.ai, ChatGPT oder Grok Build (früher Cursor) | OAuth als Person: Der Client findet die Anmeldung über die erste Antwort des Portals, und die Person erlaubt ihn auf der Zustimmungsseite |

Eine Anfrage ohne gültige Anmeldung bekommt 401 mit `WWW-Authenticate: Bearer resource_metadata="…"`. Die Metadaten unter `/.well-known/oauth-protected-resource/mcp/<Projekt-ID>` nennen Kaeso als Autorisierungsserver und den Scope `tools`. Clients weisen sich mit einem Client-ID-Metadatendokument aus oder registrieren sich selbst. Ihre Tokens gelten nur beim Portal, für das sie ausgestellt wurden, und **Trennen** unter **Tools** beendet sie sofort.

In beiden Fällen läuft ein Aufruf als Person oder Dienstkonto: als Inhaber des Schlüssels oder als die Person, die den Client erlaubt hat. Sie brauchen `tools.use` im Projekt, und ihr Tool-Zugriff entscheidet, welche Tools sie sehen ([Tools](../console/tools.md#festlegen-wer-welches-tool-aufruft)). Beide funktionieren nur von innerhalb der [erlaubten Netzwerke](../console/api-keys.md#erlaubte-netzwerke) der Organisation und des Projekts, ein Schlüssel zudem nur von innerhalb seiner eigenen; von anderswo antwortet das Portal mit 403 `permission_denied` und der Adresse des Aufrufers.

## Versionen und Methoden

Das Portal spricht MCP über Streamable HTTP in den Versionen `2025-03-26`, `2025-06-18`, `2025-11-25` und `2026-07-28`. Version `2026-07-28` ist zustandslos: Senden Sie bei jeder Anfrage `MCP-Protocol-Version`, `Mcp-Method` und bei `tools/call`, `resources/read` und `prompts/get` auch `Mcp-Name`, und tragen Sie die Version in `_meta` ein, wie beim [MCP-Server](mcp-protocol.md#protokoll). `server/discover` listet die Versionen, die das Portal spricht. Ältere Versionen beginnen mit `initialize`, und eine Anfrage ohne den Header gilt als `2025-03-26`.

| Methode | Was sie tut |
| --- | --- |
| `server/discover` | Versionen, Fähigkeiten und Serverangaben des Portals |
| `initialize`, `ping` | Der Versionsabgleich der Versionen vor `2026-07-28` und eine Lebendprüfung |
| `tools/list` | Die Tools, die Sie aufrufen dürfen. Namen bestehen aus dem Kürzel des Servers, zwei Unterstrichen und dem Namen des Tools, etwa `x__create_post` |
| `tools/call` | Ruft ein Tool mit seinen `arguments` auf. Eine gestreamte Antwort des Servers wird als Ereignisse weitergereicht |
| `resources/list`, `resources/read` | Die [Ansichten von MCP Apps](#ansichten-von-mcp-apps) der Tools, die Sie aufrufen dürfen, und die [Ressourcen der Server](#prompts-und-ressourcen-der-server), und eine davon |
| `resources/templates/list` | Die Ressourcenvorlagen der Server |
| `prompts/list`, `prompts/get` | Die [Prompts](#prompts) des Projekts und die der Server, und einer davon, mit seinen Argumenten ausgefüllt |

Benachrichtigungen bekommen 202 ohne Inhalt. Andere Methoden bekommen `-32601`, in Version `2026-07-28` mit HTTP 404. Ein Header, der fehlt oder nicht zur Anfrage passt, bekommt HTTP 400 mit `-32020`, und eine Version, die das Portal nicht spricht, `-32022`.

## Ansichten von MCP Apps

Ein Server, der mit [MCP Apps](https://modelcontextprotocol.io/extensions/apps/overview) gebaut ist, nennt für manche seiner Tools eine interaktive Ansicht, die Clients wie Claude im Gespräch zeigen. Das Portal reicht diese Ansichten weiter, sodass sie über Kaeso so funktionieren wie mit dem Server selbst:

- Kaeso teilt dem Server bei der Anmeldung und beim Auflisten der Tools mit, dass seine Clients Ansichten zeigen können (die Erweiterung `io.modelcontextprotocol/ui`), sodass Server, die Ansichten nur solchen Clients nennen, sie auch dem Portal nennen.
- Das `_meta` eines Tools erreicht den Client so, wie der Server es gelistet hat, mit der `ui://`-Adresse der Ansicht unter dem Kürzel des Servers, so wie es auch die Tool-Namen tragen: `ui://board/today` des Servers `x` heißt `ui://x/board/today`. `resources/list` listet die Ansichten der Tools, die Sie aufrufen dürfen, und `resources/read` holt eine mit Kaesos Anmeldung vom Server und reicht ihr HTML und ihr `_meta`, darunter die Content-Security-Policy der Ansicht, unverändert weiter. Die Ansicht eines Tools, das Sie nicht aufrufen dürfen, das aus ist oder auf eine Prüfung wartet, ist unbekannt: `-32002`, in Version `2026-07-28` `-32602`, wie beim [MCP-Server](mcp-protocol.md#fehler).
- Eine Ansicht ruft die Tools ihres Servers mit den Namen des Servers auf. Hat nur ein Server mit Ansichten ein Tool dieses Namens, nimmt das Portal den Namen als dieses Tool, und der Aufruf durchläuft dieselben Prüfungen, Limits und Protokolle wie jeder andere.

Das HTML einer Ansicht kommt bei jedem Lesen vom Server, und die Prüfung eines geänderten Tools umfasst seine Definition, nicht seine Ansicht.

## Prompts

Das Portal bietet die eigenen [Prompts](../console/prompts.md) des Projekts als MCP-Prompts an, die Clients wie Claude Code als Befehle anbieten. Es listet einen Prompt, der nicht archiviert ist und ein Label `production` hat, für Aufrufer mit `prompts.view` im Projekt. Für alle anderen ist die Liste leer und jeder Name unbekannt.

- **Argumente.** Jede Variable der Version mit `production` ist ein Argument. Eines ohne Standardwert ist Pflicht; die Beschreibung der anderen nennt ihren Standardwert.
- **Nachrichten.** `prompts/get` füllt die Argumente so aus, wie es `kaeso-prompt-variables` in einer Anfrage täte, und antwortet mit den Nachrichten der Version. MCP-Prompts enthalten nur Nachrichten von Nutzer und Assistent, daher kommen Systemnachrichten als Nachrichten des Nutzers, an ihrer Stelle.
- **Versionen.** Wenn Sie `production` verschieben, ändert sich, was das nächste `prompts/get` bekommt. Modell und Einstellungen der Version bleiben außen vor: Der Client sendet die Nachrichten an sein eigenes Modell.
- **Fehler.** Ein unbekannter Name, ein fehlendes oder unbekanntes Argument oder ein Wert, der kein String ist, bekommt `-32602` mit dem, was zu ändern ist.

## Prompts und Ressourcen der Server

Das Portal gibt auch die Prompts und Ressourcen der MCP-Server des Projekts weiter, an Aufrufer, die eines der eingeschalteten Tools eines Servers aufrufen dürfen: Dieselben Schalter und derselbe Tool-Zugriff entscheiden darüber wie über seine Tools. Kaeso fragt jeden Server als der Aufrufer, mit der gemeinsamen Anmeldung des Servers oder der eigenen des Aufrufers, und lässt einen Server aus, der eine Liste nicht innerhalb von 10 Sekunden liefert.

- **Prompts.** Ein Prompt eines Servers heißt wie seine Tools, mit dem Handle vorn: `draft_post` des Servers `x` ist `x__draft_post` und folgt auf die eigenen Prompts des Projekts. `prompts/get` gibt die Argumente an den Server und seine Antwort, auch eine Ablehnung, unverändert zurück. Hat ein Prompt des Projekts denselben Namen, bekommt `prompts/get` den des Projekts.
- **Ressourcen.** Die URI einer Ressource bekommt das Handle des Servers hinter ihr Schema, wie die einer Ansicht: `file:///notes/today.md` des Servers `x` ist `file://x//notes/today.md`, und seine Vorlage `notes://topics/{topic}` ist `notes://x/topics/{topic}`. `resources/read` liest die eigene URI des Servers und gibt jede URI der Antwort unter dem Namen des Portals zurück. Die `ui://`-Ressourcen eines Servers sind Ansichten von MCP Apps und kommen nur als Ansichten der Tools, die Sie aufrufen dürfen.
- **Weder protokolliert noch geprüft.** Diese Antworten stehen nicht im Anfrageprotokoll, und die Prüfung eines geänderten Tools umfasst sie nicht: Wie das HTML einer Ansicht kommen sie jedes Mal vom Server, wenn ein Client fragt.

## Fehler

| Was passiert ist | Was der Client bekommt | Protokolliert als |
| --- | --- | --- |
| Kein solches Tool im Portal | JSON-RPC-Fehler `-32602`, der sagt, die Tools neu zu listen | Nicht protokolliert |
| Das Tool ist aus, oder Ihr Tool-Zugriff schließt es aus | JSON-RPC-Fehler `-32602`, der sagt, was zu tun ist | `tool_off`, `denied` |
| Das Tool wartet auf die Prüfung durch einen Admin | JSON-RPC-Fehler `-32602` | `tool_changed` |
| Eine Tool-Aufrufrate ist erreicht | HTTP 429 mit `Retry-After` und JSON-RPC-Fehler `-32000` | `limited` |
| Kaeso kann sich beim Server nicht anmelden oder ihn nicht erreichen | Ein Tool-Ergebnis mit `isError: true` und der Meldung von Kaeso | `upstream_auth`, `upstream_unreachable` |
| Der Server antwortet zu spät, zu umfangreich oder mit einem HTTP- oder Protokollfehler | Ein Tool-Ergebnis mit `isError: true` und der Meldung von Kaeso | `timeout`, `too_large`, `upstream_error` |
| Das Tool selbst schlägt fehl | Das eigene Ergebnis des Servers mit `isError: true`, unverändert | `upstream_error` |

Das Portal wartet `mcp_portal.call_timeout` auf eine Antwort, standardmäßig 60 Sekunden, und reicht höchstens `mcp_portal.response_limit` weiter, standardmäßig 4 MiB ([Konfiguration](../self-hosting/configuration.md)). Jeder Aufruf erscheint in den [Anfrageprotokollen](../console/request-logs.md) unter **Tools**.

## Nächste Schritte

- [MCP-Portal](../concepts/mcp-portal.md): Erfahren Sie, wie Server, Projekte, Verbindungen und Prüfungen zusammenspielen.
- [Tools](../console/tools.md): Schalten Sie Tools ein und verbinden Sie Clients in der Konsole.
- [MCP-Server](mcp.md): Verwalten Sie Ihre Installation selbst aus einem Coding-Agenten.
