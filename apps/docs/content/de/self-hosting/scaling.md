---
title: Mehrere Gateways
description: Betreiben Sie mehr als ein Gateway hinter Caddy oder einem Load Balancer und wissen Sie, was sie teilen.
order: 16
---

Ein Gateway bedient Tausende Verbindungen. Reicht eines nicht, oder soll eines weiter bedienen, während ein anderes neu startet, betreiben Sie mehrere. Sie teilen alles, wovon eine Anfrage abhängt, jedes Gateway kann also jede Anfrage beantworten.

## Was Gateways teilen

Jedes Gateway einer Installation liest dasselbe PostgreSQL, Valkey und ClickHouse und behält nichts für sich, was eine Anfrage braucht:

- **PostgreSQL.** Benutzer, Sitzungen, Organisationen, Projekte, Schlüssel, Kataloge, Limits, Nutzung und Audit-Logs; eine Sitzung, die sich an einem Gateway angemeldet hat, gilt an jedem anderen.
- **Valkey.** Raten-, Token- und Budgetzähler, ein Limit gilt also über alle Gateways hinweg; der [Antwort-Cache](../console/response-cache.md); Reasoning-Kontinuität; die geteilten Caches für Schlüssel, Kataloge und Einstellungen, deren Invalidierungen jedes Gateway innerhalb einer Sekunde erhält; welche Schritte von [Alias-Routen](../concepts/alias-routes.md#übersprungene-schritte) gerade scheiterten, sodass der gescheiterte Aufruf eines Gateways den anderen erspart bleibt; die Messwerte, nach denen [Bestes-Schritte](../concepts/alias-routes.md#bestes) vergleichen. Verliert Valkey seine Daten, lässt das Gateway, das den Zähler eines Budgets neu aufbaut, die anderen zuerst schreiben, was sie in den letzten 10 Sekunden verbraucht haben. Darauf wartet es bis zu einer Sekunde. Antwortet eines nicht oder läuft es mit einem älteren Release, fehlen dessen letzte Sekunden zunächst, und Kaeso hebt den Zähler 15 Sekunden später einmal an.
- **PostgreSQL-Sperren.** Hintergrundjobs: KPMR-Sync, Update-Prüfungen, Benachrichtigungen und Aufräumarbeiten laufen auf jeweils einem Gateway, nie einmal je Gateway.
- **PostgreSQL-Leases.** Aufrufe von [Evals](../console/evals.md): Das Gateway, das einen sendet, hält ihn für eine Minute und verlängert das, solange der Aufruf läuft; läuft die Lease ab, weil dieses Gateway anhielt, sendet ein anderes den Aufruf.

Jedes Gateway behält nur für sich, was zu seinem Prozess gehört: die Anfrageprotokoll-Zeilen, die es jede Sekunde schreibt, die Nutzung, die es alle 10 Sekunden festhält, die Messungen für Bestes-Schritte, die es zweimal pro Sekunde schreibt, sein Speicherbudget für das Übersetzen von Streams und seine Metriken. Jedes protokolliert die Nutzung, die es noch nicht geschrieben hat, in einem eigenen Ordner im [Nutzungs-Spool](configuration.md#nutzungs-spool), den die Gateways des Compose-Pakets teilen; ein startendes Gateway schreibt, was gestoppte oder abgebrochene dort hinterlassen haben. Es zählt auch die Anfragen, die es gerade an jedes Modell sendet, nach denen `least_busy`-Bestes-Schritte vergleichen. Fragen Sie `/metrics` jedes Gateways ab; die Zähler addieren sich ([Zustand und Metriken](monitoring.md#metriken)).

> [!IMPORTANT]
> Halten Sie die Uhren der Gateways synchron, etwa mit NTP, auf deutlich unter eine Minute. Ein Gateway liest die Eval-Leases eines anderen nach seiner eigenen Uhr; geht seine Uhr eine Minute vor, sendet es Aufrufe, die ein anderes Gateway noch sendet.

## Bei einem PostgreSQL-Failover

Richten Sie `KAESO_POSTGRES_URL` auf eine Adresse, die dem Primary folgt, etwa den Writer-Endpunkt einer verwalteten Datenbank oder einen Namen, den Ihr Failover-Werkzeug umzieht. Jedes Gateway findet den neuen Primary dann selbst: Es ersetzt Verbindungen zu einem Server, der nicht mehr antwortet oder keine Schreibvorgänge annimmt. Anfragen, die PostgreSQL brauchen, bekommen eine 503, bis die Adresse den neuen Primary erreicht.

Das Gateway prüft eine PostgreSQL-Verbindung aus dem Pool vor jeder Nutzung, höchstens 2 Sekunden lang. Eine, die nicht antwortet, wie nach einem Failover, der die Verbindungen des alten Servers hängen ließ, schließt es zusammen mit jeder Verbindung, die vor ihr geöffnet wurde, und die Anfrage bekommt eine neue Verbindung: Sie wartet diese 2 Sekunden einmal, statt zu scheitern. Verbindungen werden nach 30 Minuten ersetzt, sodass ein Gateway die neue Adresse eines Servers erreicht. Bricht die Verbindung ab, während eine Anfrage liest, wer angemeldet ist oder was er in einer Organisation darf, liest das Gateway noch einmal auf einer anderen Verbindung; einen Schreibvorgang sendet es nie zweimal, da PostgreSQL ihn ausgeführt haben kann, bevor die Antwort verloren ging.

Nach einem Failover kann der alte Primary als Standby zurückkommen, der antwortet, aber keine Schreibvorgänge annimmt. Das Gateway behält keine neue Verbindung zu einem Server, dessen `transaction_read_only` `on` ist: Eine Anfrage wartet bis zu 5 Sekunden auf einen, der Schreibvorgänge annimmt, und bekommt dann eine 503. Der erste Schreibvorgang, den PostgreSQL als schreibgeschützt ablehnt, bekommt ebenfalls eine 503. Sobald ein Schreibvorgang abgelehnt wird oder eine neue Verbindung den Server schreibgeschützt vorfindet, ersetzt das Gateway jede zuvor geöffnete Verbindung, sodass die nächsten Schreibvorgänge den neuen Primary erreichen, sobald seine Adresse es tut.

Setzen Sie außerdem `KAESO_POSTGRES_TCP_KEEPALIVE=10s` und `KAESO_POSTGRES_TCP_USER_TIMEOUT=30s`. Ohne sie wartet eine Anweisung, die lief, als der Host oder das Netz des alten Primary verschwand, dauerhaft, denn es kommt nichts mehr, nicht einmal ein Fehler. Mit ihnen beendet TCP die Verbindung nach 30 Sekunden, und die Anfrage bekommt eine 503.

Standardmäßig sind sie aus, weil sie jede Anweisung etwas kosten. Das Gateway öffnet dann jede PostgreSQL-Verbindung selbst und reicht sie über einen Socket im Speicher an seine Datenbankbibliothek weiter. Mit PostgreSQL auf demselben Host waren das gemessen etwa 75 bis 160 Mikrosekunden mehr je Roundtrip und unter Last die Hälfte der Anweisungen pro Sekunde. Eine Modellanfrage erreicht PostgreSQL selten, daher tragen vor allem die Konsole und die Hintergrundjobs diese Kosten. Hinter PgBouncer oder einem anderen Proxy sehen die Timeouts nur den Proxy und beenden eine Verbindung deshalb nur, wenn der Proxy selbst verschwindet. Beide gelten unter Linux, wo Kaesos Images laufen; ein für macOS oder Windows gebautes Gateway ignoriert sie.

## Im Compose-Paket

Legen Sie die Zahl der Gateways in der `.env` fest und wenden Sie sie an:

```bash
echo GATEWAY_REPLICAS=2 >> .env
docker compose up -d --wait
```

Compose startet `gateway-1`, `gateway-2` und so weiter, jedes mit eigenen Speicher- und Prozessgrenzen ([Container-Grenzen](configuration.md#container-grenzen)). Caddy löst `gateway` jede Sekunde über Dockers DNS auf, sendet jede Anfrage an das Gateway mit den wenigsten offenen Verbindungen und lässt eines, das scheitert, eine Sekunde lang aus. `docker compose exec gateway` erreicht das erste, was für `kaeso-instance setup-link` und die anderen Befehle genügt.

Der Updater behandelt jedes Replikat. Können alte und neue Gateways [nebeneinander laufen](upgrades.md#der-updater), startet er die neuen neben den alten, die übergeben, sobald die neuen antworten. Sonst stoppt er alle, startet dann die neuen nacheinander und wartet, bis jedes gesund ist, damit kein altes Gateway gegen eine Datenbank läuft, die das neue gerade migriert ([der Updater](upgrades.md#der-updater)).

## Was es bringt

Gemessen am 7. November 2026 mit Docker 29.5 auf einem Apple-M-Mac, jedes Gateway auf eine CPU begrenzt, Caddy davor, der Mock-Anbieter dahinter und 64 Verbindungen, die 20 Sekunden lang Chat Completions senden: nicht gestreamt in drei Läufen (der mittlere), gestreamt in zwei (der niedrigere):

| Gateways | Anfragen pro Sekunde | Median | 99. Perzentil | Streams pro Sekunde | Median der Streams |
| --- | --- | --- | --- | --- | --- |
| 1 | 7.951 | 7,7 ms | 16,6 ms | 2.614 | 23,9 ms |
| 2 | 11.910 | 5,1 ms | 11,2 ms | 4.561 | 13,8 ms |
| 3 | 16.143 | 3,6 ms | 9,5 ms | 7.355 | 8,3 ms |

Drei Gateways bedienen doppelt so viele Completions wie eines bei halber Latenz und das 2,8-Fache der Streams, deren Übersetzung bei jedem Ereignis CPU kostet. Completions gewinnen weniger als die Zahl der Gateways, weil Caddy, der Mock-Anbieter und der Lastgenerator dieselbe Maschine teilten; auf getrennten Hosts oder mit je einer CPU bleibt der Gewinn nahe daran. Lange Streams, die auf einen echten Anbieter warten, gewinnen ebenfalls Kapazität: Jedes Gateway hat sein eigenes `KAESO_SERVER_MAX_CONNECTIONS` ([Konfiguration](configuration.md#einstellungen)).

Ein Gateway, das stoppt oder neu startet, kostet fast nie eine Anfrage, solange ein anderes läuft: Kann Caddy keine Verbindung zu ihm aufbauen, schickt es die Anfrage an ein anderes Gateway und lässt das erste eine Sekunde lang aus. Ein Gateway, das stoppen soll, beantwortet auch die Anfragen noch, die es schon erreicht haben; scheitern kann nur eine, die genau in dem Moment ankommt, in dem es schließt. Stürzt eines ab, brechen seine laufenden Antworten ab. Caddy sendet eine Modellanfrage dann nicht noch einmal, weil der Anbieter sie schon berechnet haben kann.

## Auf einer verwalteten Plattform

Die [Plattformvorlagen](platforms/index.md) nehmen die Zahl der Gateways als `GatewayCount` auf AWS und `gateway_min_instances` auf Google Cloud und `instance_count` auf DigitalOcean entgegen; Render und Railway skalieren einen Dienst aus ihren Dashboards. Der Load Balancer davor braucht nichts Klebriges, denn nichts, wovon eine Anfrage abhängt, liegt auf einem einzelnen Gateway.

Auf Kubernetes nimmt das [Helm-Chart](platforms/kubernetes.md#skalieren) `gateway.replicaCount` oder skaliert die Gateways mit einem HorizontalPodAutoscaler nach CPU, und hält eines durch Rollouts und das Leeren von Knoten am Laufen.

## Nächste Schritte

- [Konfiguration](configuration.md): `GATEWAY_REPLICAS` und die Grenzen, die jedes Gateway bekommt.
- [Zustand und Metriken](monitoring.md): Fragen Sie jedes Gateway ab und lesen Sie die Zähler, die sich addieren.
- [Upgrades](upgrades.md): Wie der Updater jedes Replikat ersetzt.
