---
title: Mit der Platform API automatisieren
nav: Automatisierung
description: Ein Projekt, ein Modell und einen Schlüssel für eine App per Skript einrichten und Nutzung und Protokolle lesen.
order: 15
---

Richten Sie alles, was eine App braucht, per Skript ein: ein Projekt, einen Anbieter-Schlüssel, ein Modell und den eigenen API-Schlüssel der App. Die Anfragen verwenden einen Plattform-Schlüssel, der mit den Rechten der Rolle Admin in der ganzen Organisation handelt.

## Voraussetzungen

- Ein Plattform-Schlüssel aus **Plattform-Schlüssel** in den Einstellungen der Organisation, in der Umgebungsvariable `KAESO_PLATFORM_KEY` ([Plattform-Schlüssel](../console/api-keys.md#plattform-schlüssel)).
- Die ID der Organisation, `org_…`, aus der Adresse der Konsole.
- Ein Anthropic-API-Schlüssel in `ANTHROPIC_API_KEY`, sofern die Organisation noch keinen hat.
- `curl` und `jq`.

Legen Sie die Adresse der Organisation in einer Variable ab, mit der ID Ihrer Organisation anstelle von `org_…`:

```bash
ORG_URL=https://kaeso.example.com/platform/v1/orgs/org_…
```

## Projekt erstellen

Erstellen Sie das Projekt und behalten Sie seine ID:

```bash
PROJECT=$(curl -s "$ORG_URL/projects" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"name": "Support bot"}' | jq -r .id)
```

`PROJECT` enthält nun die ID des neuen Projekts, `proj_…`.

## Anbieter-Schlüssel hinzufügen

Fügen Sie den Anthropic-Schlüssel der Organisation hinzu. Überspringen Sie diesen Schritt, wenn die Organisation schon einen hat.

```bash
curl -s "$ORG_URL/credentials" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d "$(jq -n --arg secret "$ANTHROPIC_API_KEY" \
    '{provider: "anthropic", name: "Production", secret: $secret}')"
```

Der erste Schlüssel eines Anbieters wird sein Standard, den jedes Projekt verwendet, solange Sie ihm keinen anderen zuweisen. Die Antwort zeigt nur die letzten vier Zeichen des Schlüssels, und Kaeso zeigt das Secret nie wieder.

## Modell hinzufügen

Fügen Sie Claude Haiku dem Katalog des Projekts hinzu:

```bash
curl -s "$ORG_URL/projects/$PROJECT/models" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"provider": "anthropic", "model_id": "claude-haiku-4-5"}'
```

Kaeso übernimmt Preise, Limits und Fähigkeiten des Modells von [KPMR](../kpmr/index.md), und die Antwort zeigt sie.

## Schlüssel der App erstellen

Geben Sie der App ein Dienstkonto mit der Rolle Entwickler, damit ihr Schlüssel nicht an einer Person hängt. Erstellen Sie dann einen Schlüssel dafür, der nach 90 Tagen abläuft:

```bash
ACCOUNT=$(curl -s "$ORG_URL/projects/$PROJECT/service-accounts" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{"name": "support-bot", "role": "developer"}' | jq -r .id)

KAESO_API_KEY=$(
  curl -s "$ORG_URL/projects/$PROJECT/service-accounts/$ACCOUNT/keys" \
    -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
    -H "content-type: application/json" \
    -d '{"name": "support-bot", "expires_in_days": 90}' | jq -r .secret
)
```

`KAESO_API_KEY` enthält nun den Schlüssel der App, `sk-kso-…`. Kaeso zeigt das Secret eines Schlüssels nur einmal, legen Sie es also dort ab, wo die App es liest.

## Modell aufrufen

Senden Sie eine Anfrage mit dem neuen Schlüssel, so wie die App es tun wird:

```bash
curl https://kaeso.example.com/v1/messages \
  -H "x-api-key: $KAESO_API_KEY" \
  -H "anthropic-version: 2023-06-01" \
  -H "content-type: application/json" \
  -d '{
    "model": "claude-haiku-4-5",
    "max_tokens": 1024,
    "messages": [
      {"role": "user", "content": "Write a haiku about gateways."}
    ]
  }'
```

Die Antwort ist eine Messages-Antwort von Claude. Wie die App ihr SDK einrichtet, zeigt die [Modell-API](model-api.md).

## Nutzung und Protokolle lesen

Lesen Sie die Nutzung des Projekts nach Modell und seine zehn neuesten Anfragen:

```bash
curl -s "$ORG_URL/projects/$PROJECT/usage?group_by=model" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY"
curl -s "$ORG_URL/projects/$PROJECT/logs?limit=10" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY"
```

Eine Anfrage erscheint innerhalb weniger Sekunden in den Protokollen. Die Nutzung enthält Kosten, wenn der Aufrufer das Recht `costs.view` hat, und nimmt diese Query-Parameter:

- `group_by`: `day` (Standard), `week`, `month`, `model`, `provider`, `key`, `member`, `route`, `billed_to` oder `source`, für die Organisation auch `project`. Der Schlüssel einer Route lautet `<Format der App>:<Format des Anbieters>:<Anbieter>`, etwa `openai_responses:anthropic_messages:anthropic`. `billed_to` gruppiert nach dem Anbieterschlüssel, der bezahlt hat, dem letzten, mit dem eine Anfrage gesendet wurde; sein Schlüssel ist `none` für Anfragen, die an keinen Anbieter gingen. `billed_to=<key>` filtert danach wie die Filter unten. `source` trennt die eigenen Anfragen des Gateways (`gateway`) von denen, die eine [Quelle](../concepts/sources.md) gemeldet hat (ihre `src_…`-ID); nach `key` gruppiert sind die Anfragen einer Quelle `source:<id>`, und ein Schlüsselfilter lässt sie weg.
- `from` und `to`: Tage, etwa `2026-08-15`. Nach Tagen gruppiert liegen sie höchstens 400 Tage auseinander.
- `time_zone`: wessen Tage, Wochen, Monate und Stunden, `UTC` (Standard) oder `instance` für die Zeitzone der Instanz, wie die Konsole fragt. Die Antwort nennt sie in `time_zone`: Einige Minuten nach einem Update auf diese Version oder einer Änderung der Zone, solange die Tage gezählt werden, antwortet `instance` mit den bisherigen Tagen. `usage/span` und `usage/split` nennen in `time_zone_since` auch den ersten Tag, der in dieser Zone gezählt ist, wenn es Nutzung von davor gibt.
- `model`, `provider`, `key`, `member`, `route` und `source`: nur die Nutzung einer Gruppe, geschrieben als `key` ihrer Gruppierung, etwa `model=openai/gpt-5` oder `key=playground`. Filter lassen sich miteinander und mit jedem `group_by` kombinieren: `group_by=day&model=openai/gpt-5&key=key_…` ist die tägliche Nutzung eines Modells über einen Schlüssel. Die Nutzung der Organisation nimmt außerdem `project`.
- `usage/split` teilt einen Zeitraum in seine größten Gruppen und vergleicht jede mit dem Zeitraum davor: `by=project` und, für die Teile jeder Gruppe, `then=model`. `step` ist `day` (Standard, höchstens 400 Tage auseinander), `week` oder `month`, beide so weit zurück, wie es Nutzung gibt, oder `hour` (höchstens 7 der letzten 95 Tage). `top` und `then_top` (1 bis 500, ohne Angabe 7) legen fest, wie viele aufgeführt werden, `also` nennt eine Gruppe, die auch dann dabei ist, wenn sie klein ist, `top_by` wonach: `requests` (Standard), `tokens`, `errors` oder, mit dem Recht auf Kosten, `cost`. Alles andere steht in `other`; so ergeben die Gruppen immer `total`, und ihre Änderungen auch. Jede Gruppe hat einen Wert für jeden Schritt, jetzt und davor, und für den ganzen Zeitraum ihre Kosten in US-Dollar (`cost_usd`), ihre Anfragen ohne bekannten Preis (`unpriced`) und ihre Medien (`media`). Nach Stunde, Tag und Woche liegt der Zeitraum davor ganze Wochen zurück, damit ein Montag neben einem Montag steht; nach Monat sind es dieselben Tage einige Monate früher. `before_counted` sagt, ob damals schon etwas gezählt wurde. Nach `client`, `repository`, `branch`, `alias` und `error_kind` liest es das Anfrageprotokoll, über höchstens 90 Tage, und `times=true` ergänzt je Gruppe den Median und das 95. Perzentil der Antwortzeit.
- `overview`, neben `usage`, sagt, wie es gerade steht. `today` enthält den Tag nach Viertelstunden, einen üblichen Tag (der Median desselben Wochentags der letzten vier Wochen oder, solange es davon weniger als zwei gibt, der letzten sieben Tage) mit dem, was er bis zu dieser Uhrzeit verbraucht hat, die Stunden jedes Projekts oder, für ein Projekt, jedes Modells, und wie lange Antworten in der letzten Stunde gebraucht haben. `month` enthält seine Tage, wo er enden wird, und sein Budget. `needs` führt auf, was auf jemanden wartet, das Dringendste zuerst: abgelehnte Anbieter-Schlüssel, Budgets, die ausgehen, Modelle, die abgeschaltet werden, neue Modelle und geänderte Tools, über die jemand entscheiden muss, MCP-Server, die eine Anmeldung brauchen, API-Schlüssel, die ablaufen, Webhooks, die Kaeso ausgeschaltet hat, und Stunden mit weit mehr Fehlern als üblich. Was der Aufrufer nicht sehen darf, ist `null` oder fehlt, und `needs.missing` nennt, was nicht gelesen werden konnte. `today` ist ein Tag in der Zeitzone der Instanz, die `time_zone` nennt, von `starts_at` bis `ends_at`; die Tage von `month` ebenso.
- `usage/span` antwortet mit dem ersten und letzten Tag mit Nutzung, damit Sie einen langen Zeitraum nach Woche oder Monat lesen können.
- `usage/timeline` liest das Anfrageprotokoll nach `step=minute` (höchstens 2 Tage) oder `step=hour` (höchstens 62 Tage), von `from` bis `to`, Zeiten in RFC 3339; ohne sie liest es den letzten Tag. Mit `time_zone=instance` beginnen die Stunden, wenn die Uhren der Instanz eine volle Stunde zeigen, in Indien also zur halben Stunde in UTC. Es braucht Anfrageprotokolle. Es nimmt dieselben Filter und `failed`. Mit `group_by` hat es pro Schritt einen Eintrag für jedes Modell, jeden Anbieter, Schlüssel, jedes Mitglied, jede Route, jede Fehlerart (`error_kind`), jeden Alias (`alias`, leer für Anfragen, die ein Modell nannten), jeden Endpunkt (`endpoint`), jeden HTTP-Status (`status`), jedes Ergebnis des Antwort-Caches (`response_cache`: `hit`, `miss` oder `bypass`, leer, wo der Cache aus war), jede Client-App (`client`, leer ohne User-Agent), jede Quelle (`source`) oder, für die Organisation, jedes Projekt, und `top` behält die 1 bis 50 Gruppen mit den meisten Anfragen. Jeder Eintrag hat den Median, das 95. Perzentil und die längste Dauer seiner Anfragen (`duration_p50_ms`, `duration_p95_ms`, `duration_max_ms`; `null`, wenn keine eine bekannte Dauer hat, etwa beobachtete Anfragen einer Quelle ohne Zeiten) sowie Median und 95. Perzentil der Zeit bis zum ersten Byte des Anbieters (`ttfb_p50_ms`, `ttfb_p95_ms`), in Millisekunden. Die Gruppen nach Alias, Endpunkt, Status und Antwort-Cache gibt es nur hier, nicht in `usage`; die Anfragen eines Eintrags zeigt das Anfrageprotokoll mit den Filtern `status` oder `response_cache`. Ein beendeter Videojob oder eine beendete Bildgenerierung fügt Kosten und Tokens dem Eintrag seines Endes hinzu, ist dort aber keine eigene Anfrage und hat keine Dauer. `usage` zählt sie am Tag seines Starts, unter dessen Budgets er lief.

Jede Zeile der Nutzung hat `cache_hit_rate`, den Anteil ihrer Eingabe, der aus dem Cache gelesen wurde, von 0 bis 1. Sie ist `null` für eine Zeile ohne Eingabe und für Routen von Embeddings, die nie zwischengespeichert werden. Nach `model` ist `name` einer Zeile der Name des Modells in [KPMR](../kpmr/index.md), etwa `Gemini 4 Carbon`, und `null` für ein Modell, das KPMR nicht kennt.

Die Protokolle nehmen `ingress_dialect` und `egress_dialect`, um eine Route zu wählen, etwa `logs?ingress_dialect=openai_responses&egress_dialect=anthropic_messages`, `source_id` für die Anfragen, die eine Quelle gemeldet hat (auch Tool-Aufrufe nehmen es; `key=source:<id>` geht ebenso, wie die Nutzung sie nennt), und `min_duration_ms`, um langsame Anfragen zu finden, etwa die über dem `duration_p95_ms` eines Eintrags. Ihr Export nimmt dieselben Filter.

Hängen Sie die ID eines Protokolleintrags an, um eine einzelne Anfrage zu lesen, etwa `logs/req_…`. Er enthält den Inhalt der Anfrage, wenn das Projekt Inhalte protokolliert.

## Schlüssel der App rotieren

Ersetzen Sie den Schlüssel der App, bevor er abläuft, oder sofort, wenn er offengelegt wurde. Das Rotieren erstellt einen neuen Schlüssel mit demselben Namen, Zugriff, denselben Modellen und Limits, und der alte Schlüssel funktioniert noch `grace_hours` lang: 0, 1, 24 oder 168. Ermitteln Sie die ID des Schlüssels und rotieren Sie ihn mit einer Schonfrist von 24 Stunden:

```bash
KEY=$(curl -s "$ORG_URL/projects/$PROJECT/keys?service_account=$ACCOUNT" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" | jq -r '.data[0].id')

KEY_URL="$ORG_URL/projects/$PROJECT/service-accounts/$ACCOUNT/keys/$KEY"
KAESO_API_KEY=$(
  curl -s "$KEY_URL/rotate" \
    -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
    -H "content-type: application/json" \
    -d '{"grace_hours": 24, "expires_in_days": 90}' | jq -r .secret
)
```

`KAESO_API_KEY` enthält jetzt den neuen Schlüssel. Hinterlegen Sie ihn innerhalb von 24 Stunden dort, wo die App ihn liest; danach läuft der alte Schlüssel ab. `rotated_from` des neuen und `replaced_by` des alten Schlüssels verbinden die beiden, und Anfrageprotokolle und Nutzung behalten die eigene ID jedes Schlüssels.

## Stattdessen einen Projektschlüssel verwenden

Ein API-Schlüssel mit Plattformzugriff funktioniert innerhalb seines eigenen Projekts genauso, mit den Rechten seines Mitglieds oder Dienstkontos. Senden Sie ihn als `Authorization: Bearer sk-kso-…`. Er kann mit `models.manage` Modelle hinzufügen und mit `usage.view` und `logs.metadata.view` Nutzung und Protokolle lesen.

Projekte erstellen und Anbieter-Schlüssel hinzufügen sind Rechte der Organisation, die ein Projektschlüssel nie hat. Ein Schlüssel, der einem Mitglied gehört, kann mit `POST orgs/{org}/projects/{project}/keys` weitere Schlüssel für dieses Mitglied erstellen, innerhalb seiner eigenen Grenzen: keinen mit Tools, die ihm fehlen, mit Modellen, die er nicht nutzen darf, oder mit späterem Ablauf, gar keinen, solange eigene Limits für ihn gelten, und er rotiert keinen anderen Schlüssel. Mit `limits.manage` oder `tools.manage` ändert er Modell-Listen, Tools-Listen und Limits nur so, dass er seine eigenen nie erweitert und nichts lockerer lässt als sich selbst: keine weitere Liste für sich, sein Mitglied oder einen anderen Schlüssel, und er erhöht, lockert oder entfernt kein Limit, das für ihn gilt, und keines eines anderen Mitglieds oder Schlüssels, solange eigene Limits für ihn gelten. [API-Schlüssel](../console/api-keys.md) erklärt, wie Sie einem Schlüssel Plattformzugriff geben.

## Stattdessen eine Sitzung verwenden

Melden Sie sich mit einem Passwort an, legen Sie das Sitzungs-Cookie in einer Datei ab, und senden Sie `Origin` mit jeder Anfrage, die etwas ändert:

```bash
JAR=$(mktemp)

curl -s -c "$JAR" https://kaeso.example.com/platform/v1/auth/password \
  -H "Origin: https://kaeso.example.com" \
  -H "content-type: application/json" \
  -d '{
    "email": "owner@example.com",
    "password": "correct horse battery staple"
  }'
```

Die Anfragen oben funktionieren dann mit `-b "$JAR" -H "Origin: https://kaeso.example.com"` anstelle des Headers `Authorization`. Eine Sitzung handelt mit Ihren eigenen Rechten und erstellt mit `POST orgs/{org}/projects/{project}/keys` Schlüssel für Ihren eigenen Benutzer.

Ist die Zwei-Faktor-Authentifizierung aktiv, antwortet `auth/password` mit 202 und einer `challenge`. Senden Sie sie an `POST auth/totp` mit `{"challenge": "…", "code": "123456"}` oder mit `recovery_code` anstelle von `code`. Die Anmeldung mit Passwort funktioniert nur, solange sie für die Installation eingeschaltet ist, was der Standard ist. In einer neuen Installation registriert sich der erste Benutzer über den Einrichtungslink von `kaeso-instance setup-link` ([Installation](../self-hosting/installation.md)).

## Nächste Schritte

- [Platform API](platform-api.md): Jede Route, die Konventionen, Fehler und Rechte nachschlagen.
- [API-Schlüssel](../console/api-keys.md): Einen Schlüssel auf die Modelle und Raten beschränken, die eine App braucht.
- [Limits und Budgets](../console/limits-and-budgets.md): Anfragen, Token und Ausgaben eines Projekts begrenzen.
