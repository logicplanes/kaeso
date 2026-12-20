---
title: Open WebUI
description: Binden Sie Open WebUI an Ihre Installation an und ordnen Sie die Chats jeder Person ihr zu.
order: 7
---

Open WebUI erreicht Kaeso als OpenAI-Endpunkt, mit einem Schlüssel für alle oder mit der eigenen Anmeldung jeder Person.

## Open WebUI anbinden

Setzen Sie `OPENAI_API_BASE_URL=https://kaeso.example.com/v1` und `OPENAI_API_KEY` ([Einstellungen von Open WebUI](https://docs.openwebui.com/reference/env-configuration)).

Für seine Dokumentsuche über Kaeso setzen Sie außerdem `RAG_EMBEDDING_ENGINE=openai`, `RAG_OPENAI_API_BASE_URL=https://kaeso.example.com/v1` und `RAG_OPENAI_API_KEY`; die Werte der Chat-Verbindung übernimmt es nicht. Nennen Sie ein Embedding-Modell des Projekts in `RAG_EMBEDDING_MODEL`.

## Chats jeder Person zuordnen

Mit einem Schlüssel zählt jeder Chat in Open WebUI für dessen Inhaber. Open WebUI kann stattdessen das Zugriffstoken aus der Anmeldung jeder Person senden; Kaeso protokolliert, begrenzt und berechnet dann jede Anfrage als die dieses Mitglieds. Kaeso prüft Signatur, Aussteller, Zielgruppe und Gültigkeit des Tokens selbst, ohne Ihren Anbieter bei jeder Anfrage zu fragen. Beide Apps müssen Personen über den OIDC-Anbieter der Organisation anmelden.

1. Öffnen Sie in Kaeso die **API-Schlüssel** des Projekts, wählen Sie **Identitätsanbieter-Token** und dann **Tokeneintrag hinzufügen**. Geben Sie einen Namen wie `open-webui` und die Zielgruppe ein, die Ihr Anbieter in Zugriffstoken für Kaeso schreibt. Limits und Modellbeschränkungen des Eintrags gelten für ganz Open WebUI, zusätzlich zu denen jedes Mitglieds.
2. Stellen Sie in Open WebUI die Authentifizierung der Verbindung auf **OAuth** und ergänzen Sie den Header `x-kaeso-project` mit der Projekt-ID, die der Eintrag zeigt, in den [Verbindungseinstellungen](https://docs.openwebui.com/getting-started/quick-start/connect-a-provider/starting-with-openai-compatible/) oder in der Umgebung:

```dotenv
OPENAI_API_BASE_URL=https://kaeso.example.com/v1
OPENAI_API_KEY=
OPENAI_API_CONFIGS={"0":{"enable":true,"auth_type":"system_oauth","headers":{"x-kaeso-project":"<project-id>"}}}
OAUTH_SCOPES=openid email profile offline_access <kaeso-api-scope>
BYPASS_MODEL_ACCESS_CONTROL=true
```

3. Alle melden sich einmal per SSO bei Kaeso an, damit Kaeso weiß, wessen Token es ist, und brauchen im Projekt das Recht **Modelle aufrufen**. Wer das Projekt oder die Organisation verlässt, wird sofort abgewiesen, auch solange das Token noch gilt. Wen Ihr Anbieter sperrt, der behält sein aktuelles Token bis zum Ablauf, sofern SCIM ihn nicht aus Kaeso entfernt.

Open WebUI zeigt die Modelle einer Verbindung nur seinen Admins, bis sie sie freigeben. Kaeso prüft jede Anfrage mit den Rechten der Person selbst, also überlässt `BYPASS_MODEL_ACCESS_CONTROL=true` das Kaeso. Alle sehen dann die Modelle, und Kaeso beantwortet nur, was Projekt, Mitgliedschaft und Eintrag erlauben. Titel, Tags und Folgevorschläge nutzen dasselbe Token und zählen für diese Person; ein günstigeres **Task Model** in Open WebUI hält sie preiswert.

Ein Token ruft Modelllisten, Chat Completions, Embeddings, Bilder und die Responses API auf. Kaeso speichert dafür keine Antworten beim Anbieter: Lassen Sie `store` weg oder setzen Sie es auf false, wie Open WebUI es tut. Die Platform API, das MCP-Portal und gespeicherte Aufträge wie Batches nehmen nur Kaeso-API-Schlüssel.

Fordern Sie `offline_access` an, wo Ihr Anbieter es für Aktualisierungstoken braucht; ohne eines melden sich Personen nach Ablauf ihres Tokens erneut an. Open WebUI erneuert ein Token fünf Minuten vor Ablauf, also vermeidet eine Gültigkeit von 15 Minuten oder mehr eine Erneuerung bei jeder Anfrage. Ist Ihr Anbieter nicht erreichbar, nimmt Kaeso weiter Token an, die mit Schlüsseln aus der letzten Stunde signiert sind.

Ein Eintrag nimmt jedes gültige Token mit seiner Zielgruppe an, das von einem Mitglied stammt, das Modelle aufrufen darf. Grenzen Sie das auf die gemeinte App ein:

- **Client-IDs:** Tragen Sie im Eintrag die Client-IDs der Apps ein, die Token senden dürfen, etwa die von Open WebUI. Kaeso vergleicht sie mit dem Claim `azp`, `appid`, `client_id` oder `cid` des Tokens und lehnt ein Token ab, das für eine andere App ausgestellt wurde oder keine App nennt.
- **Erlaubte Netzwerke:** Tragen Sie im Sheet des Eintrags die Netzwerke ein, aus denen Token kommen dürfen, etwa die Adresse des Servers von Open WebUI. Ein Token, das ein Browser oder ein anderer Rechner sendet, wird dann abgelehnt. Die Liste liegt innerhalb der [erlaubten Netzwerke](../console/api-keys.md#erlaubte-netzwerke) des Projekts und der Organisation.
- **Eine eigene Zielgruppe für Kaeso:** Manche Zielgruppen stehen in den Token jeder App, etwa `account` bei Keycloak, `api://default` bei Okta oder die URL des Ausstellers selbst. Kaeso nimmt eine solche nur zusammen mit Client-IDs an.

Ein Token, das Kaeso nicht prüfen kann, erhält für jede Ursache dieselbe Meldung. Ein gültiges Token erfährt, ob dem Mitglied der Zugriff fehlt, die App nicht eingetragen oder die Adresse nicht erlaubt ist, damit die Person weiß, wen sie fragen muss.

Zugriffstoken müssen die Zielgruppe des Eintrags und dasselbe `sub` tragen wie die Anmeldung der Person bei Kaeso:

- **Microsoft Entra ID** gibt einer Person für jede App-Registrierung ein anderes `sub`. Wählen Sie in der App-Registrierung, mit der Kaeso anmeldet, **API verfügbar machen**, fügen Sie einen Bereich wie `access_as_user` hinzu und setzen Sie im Manifest `requestedAccessTokenVersion` auf 2 (`accessTokenAcceptedVersion` in älteren Manifesten). Geben Sie der App-Registrierung von Open WebUI diese Berechtigung, tragen Sie `api://<kaeso-client-id>/access_as_user` in `OAUTH_SCOPES` ein und verwenden Sie die Anwendungs-ID (Client-ID) von Kaeso als Zielgruppe des Eintrags.
- **Keycloak:** Fügen Sie einem Client-Bereich des Clients von Open WebUI einen **Audience**-Mapper mit der Zielgruppe des Eintrags hinzu und fordern Sie diesen Bereich an.
- **Auth0:** Legen Sie eine API an, deren Kennung die Zielgruppe des Eintrags ist, und setzen Sie `OAUTH_AUDIENCE` in Open WebUI darauf.
- **Okta** schreibt in das `sub` eines Zugriffstokens den Anmeldenamen und in das eines ID-Tokens die Benutzer-ID, daher passen seine Token zu keinem Kaeso-Konto.
- Google gibt Zugriffstoken aus, die Kaeso nicht prüfen kann, und Organisationen mit SAML-Anmeldung haben keinen OIDC-Aussteller; beide funktionieren nicht mit Tokeneinträgen.

## Nächste Schritte

- [API-Schlüssel](../console/api-keys.md): Beschränken Sie den Schlüssel von Open WebUI auf die Modelle, die es braucht, oder geben Sie ihm ein Ablaufdatum.
- [Limits und Budgets](../console/limits-and-budgets.md): Begrenzen Sie, wie viele Token oder wie viel Geld jede Person verbrauchen kann.
