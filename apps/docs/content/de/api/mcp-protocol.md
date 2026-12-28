---
title: MCP-Protokoll, Tokens und Richtlinien
description: Protokoll und Fehler des MCP-Servers, seine Tokens und OAuth-Endpunkte, die Richtlinien für Agenten und was Kaeso aufzeichnet.
order: 17
---

Diese Seite ist die Referenz für alle, die einen MCP-Client für Kaeso bauen oder Agenten steuern: wie der Server MCP spricht, mit welchen Fehlern er antwortet, seine Tokens und OAuth-Endpunkte, die zwei Richtlinien, die jeden Agenten begrenzen, was Kaeso von der Arbeit eines Agenten aufzeichnet, und die Routen, mit denen die Konsole Agenten verwaltet. Wie Sie einen Client verbinden, sich anmelden und Rechte wählen, steht unter [MCP-Server](mcp.md).

## Protokoll

- **Adresse.** `POST https://kaeso.example.com/mcp`.
- **Transport.** Streamable HTTP mit einer JSON-RPC-Nachricht pro Anfrage, beantwortet mit JSON. `enable_toolsets` antwortet mit einem Event-Stream, der zuerst `notifications/tools/list_changed` trägt, wenn es die Liste geändert hat und der Client `text/event-stream` annimmt. In `2026-07-28` antwortet `subscriptions/listen` mit einem Stream von `notifications/tools/list_changed` für den Agenten, der nach 30 Minuten endet. `GET` und `DELETE` erhalten 405 mit `Allow: POST`.
- **Protokollversionen.** `2026-07-28`, `2025-11-25`, `2025-06-18` und `2025-03-26`. Version `2026-07-28` ist zustandslos: Senden Sie bei jeder Anfrage `MCP-Protocol-Version`, `Mcp-Method` und bei `tools/call` und `resources/read` auch `Mcp-Name`, und tragen Sie die Version in `_meta` ein. Ältere Versionen beginnen mit `initialize`, das die Version des Clients erhält, wenn Kaeso sie spricht, sonst `2025-11-25`. In `2026-07-28` nennt jedes Ergebnis den Server in `_meta` als `io.modelcontextprotocol/serverInfo`.
- **Methoden.** `server/discover`, `initialize`, `ping`, `tools/list`, `tools/call`, `resources/list`, `resources/templates/list`, `resources/read` und, in `2026-07-28`, `subscriptions/listen`. Benachrichtigungen erhalten 202.
- **Authentifizierung.** `Authorization: Bearer kso_at_…`.
- **`Origin`.** Optional. Wenn gesendet, muss es der Origin Ihrer Installation oder einer aus `KAESO_CORS_ALLOWED_ORIGINS` sein.
- **Body.** Höchstens `KAESO_BODY_LIMITS_PLATFORM_API`, standardmäßig 1 MiB.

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

In älteren Versionen erhält eine unbekannte Methode den JSON-RPC-Fehler `-32601` mit Status 200, ein unbekanntes Tool `-32602`. Eine unbekannte Ressource erhält `-32002`, in Version `2026-07-28` `-32602`. Ein fehlgeschlagener Tool-Aufruf antwortet 200 mit `isError: true` und dem Text `<type>: <message>`. Der Typ ist der [Fehlertyp](platform-api.md#fehler) der Platform API oder `insufficient_rights` für ein [fehlendes Recht](mcp.md#fehlende-rechte).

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

- `GET /.well-known/oauth-protected-resource/mcp`: Die Ressourcen-Metadaten: die Adresse von `/mcp`, Kaeso als Autorisierungsserver und der Scope `kaeso`. Auch unter `/.well-known/oauth-protected-resource`.
- `GET /.well-known/oauth-protected-resource/mcp/{project}`: Das MCP-Portal eines Projekts als eigene Ressource, `/mcp/proj_…`, mit dem Scope `tools`.
- `GET /.well-known/oauth-authorization-server`: Die Metadaten des Autorisierungsservers: die Endpunkte unten, `S256` als einzige PKCE-Methode, nur öffentliche Clients (`none`), Client-ID-Metadatendokumente und `iss` in jeder Weiterleitung (RFC 9207).
- `POST /oauth/register`: Registriert einen Client (RFC 7591) mit 1 bis 10 Weiterleitungs-URIs und antwortet mit seiner `client_id` (`cli_…`). Eine Weiterleitungs-URI nutzt HTTPS, eine Loopback-Adresse mit beliebigem Port oder ein privates Schema.
- `GET /oauth/authorize`: Nimmt `response_type=code`, `client_id`, `redirect_uri`, `state` und `code_challenge` mit `code_challenge_method=S256`. `resource` ist, wenn gesendet, die Adresse von `/mcp` mit `scope` `kaeso` oder das Portal eines Projekts mit `scope` `tools`, und `state` hat höchstens 2.000 Zeichen. Eine abgelehnte Anfrage geht mit `error` an eine Loopback-Weiterleitungs-URI oder eine mit privatem Schema zurück, sobald jemand einen Agenten dieses Clients autorisiert hat. Vorher und bei einer HTTPS-URI zeigt stattdessen die Konsole den Fehler.
- `POST /oauth/token`: Formularkodiert. `grant_type=authorization_code` mit `code`, `client_id`, `code_verifier` und, wie OAuth 2.0 es verlangt, `redirect_uri`, das dann das autorisierte sein muss (Clients nach OAuth 2.1 lassen es weg); oder `grant_type=refresh_token` mit `refresh_token` und `client_id`; oder `grant_type=urn:ietf:params:oauth:grant-type:device_code` mit `device_code` und `client_id`.
- `POST /oauth/device_authorization`: Formularkodiert `client_id` und bei Bedarf `scope` und `resource` (RFC 8628), für Agenten ohne Browser wie die [Kaeso-CLI](../cli/index.md). Die Antwort enthält einen `device_code`, einen `user_code` aus acht Buchstaben wie `BCDF-GHJK`, die Seite `/device` der Konsole als `verification_uri`, `expires_in` von 900 Sekunden und ein `interval` von 5 Sekunden. Sie geben den Code unter `/device` ein und gelangen zur Zustimmungsseite. Bis Sie entscheiden, antwortet der Token-Endpunkt mit `authorization_pending`, oder mit `slow_down`, wenn ein Client öfter als im Intervall fragt; danach antwortet er einmal mit den Tokens oder mit `access_denied`. Ein abgelaufener Code erhält `expired_token`.
- `POST /oauth/revoke`: Formularkodiertes `token`. Beendet die Anmeldung, zu der das Token gehört, und antwortet 200 auch für ein unbekanntes Token.

Eine Loopback-Weiterleitungs-URI darf ihren Port bei jeder Anmeldung ändern, wie RFC 8252 es erlaubt. Host und Pfad müssen wie registriert bleiben.

Statt sich zu registrieren, kann ein Client die HTTPS-Adresse seines Client-ID-Metadatendokuments als `client_id` nutzen, wie claude.ai es tut. Kaeso lädt das Dokument, höchstens 5 KiB, nur von einer öffentlichen Adresse, welche Netze `mcp_servers.allowed_networks` auch öffnet, und behält es 10 Minuten. Das Dokument muss diese Adresse als `client_id` nennen, seine Weiterleitungs-URIs auflisten und keine Client-Authentifizierung verlangen; die Zustimmungsseite zeigt den Host, von dem es stammt.

Ein Agent behält seine `client_id` über Neustarts hinweg, aber Kaeso löscht Registrierungen, aus denen nie eine Anmeldung wurde, und eine neue Datenbank hat keine. Meldet sich ein Agent mit einer `client_id` an, die Kaeso nicht kennt, und mit einer Loopback-Weiterleitungs-URI, registriert Kaeso ihn unter dieser ID erneut als „MCP client“, und die Anmeldung geht weiter. Auf der Zustimmungsseite können Sie ihn umbenennen. Bei jeder anderen Weiterleitungs-URI sagt die Konsole, dass sie den Agenten nicht kennt.

Jeder kann einen Client registrieren und eine Anmeldung öffnen, deshalb begrenzt Kaeso beides. Jede Adresse darf 20 Clients pro Stunde registrieren und alle 15 Minuten 30 Anmeldungen öffnen sowie 120 Token- und 30 Widerrufsanfragen senden. Fragen nach einem Gerätecode zählen getrennt, bis zu 900 alle 15 Minuten, und jedes Konto darf alle 15 Minuten 10 Gerätecodes eingeben. Darüber hinaus antwortet der Endpunkt mit 429, `temporarily_unavailable` und `Retry-After`, und `/oauth/authorize` öffnet die Konsole, die Sie warten lässt. Kaeso behält höchstens 1.000 Registrierungen ohne Anmeldung, die ältesten fallen zuerst weg, und von jedem Client die 20 neuesten Anmeldeanfragen. Unbekannte Access-Tokens zählen zur [Drosselung von API-Schlüsseln](../self-hosting/configuration.md#drosselung-von-api-schlüsseln).

## Richtlinien

Zwei Richtlinien begrenzen jeden Agenten, und kein Agent kann sie ändern:

| Richtlinie | Einstellungen | Standard | Geändert von |
| --- | --- | --- | --- |
| Die der Instanz | Ob sich Agenten überhaupt anmelden dürfen, und das Höchste, was Agenten von Instanz-Admins auf der Instanz haben dürfen | An, **Konfigurieren** | Einem Instanz-Admin ([Instanzverwaltung](../console/instance-administration.md#agenten-zulassen)) |
| Die einer Organisation | Ob die Agenten von Mitgliedern in ihr handeln dürfen, und das Höchste, was sie dort haben dürfen | An, **Vollzugriff** | Einem Mitglied mit **Rollen zuweisen** ([Organisationen und Projekte](../console/organizations-and-projects.md#agenten-von-mitgliedern-zulassen)) |

Eine engere Richtlinie gilt für jeden Agenten ab seiner nächsten Anfrage. Sind Agenten für die Installation abgeschaltet, erhält jeder Agent 403. Sind sie für eine Organisation abgeschaltet, erhalten Agenten dort 403 und arbeiten anderswo weiter.

Die [erlaubten Netzwerke](../console/api-keys.md#erlaubte-netzwerke) einer Organisation und eines Projekts gelten auch für Agenten: In einer Organisation oder einem Projekt mit Liste kommt der Aufruf eines Agenten nur von einer Adresse innerhalb der Liste durch und erhält sonst 403 `permission_denied`, der die Adresse nennt. Die anderen Organisationen des Agenten sind davon nicht betroffen.

## Aktivität und Audit

Kaeso bewahrt jeden Tool-Aufruf eines Agenten 90 Tage auf: das Tool, sein Ziel, das Ergebnis, die Zeit und die IP-Adresse. Sie lesen ihn auf der Seite des Agenten unter **Einstellungen** › **Konto** › **Agenten** ([Agenten verwalten](../console/account.md#agenten-verwalten)).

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

## Nächste Schritte

- [MCP-Server](mcp.md): Verbinden Sie einen Client, melden Sie sich an und legen Sie fest, was der Agent darf.
- [Platform API](platform-api.md): Rufen Sie die Routen hinter jedem Tool mit einem Plattformschlüssel auf.
- [MCP-Portal-API](mcp-portal.md): Geben Sie Clients die Tools der eigenen MCP-Server eines Projekts.
