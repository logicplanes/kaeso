---
title: Konfiguration
description: Jede Einstellung einer Kaeso-Installation, wohin sie gehört und wie das Gateway sie liest.
order: 6
---

Ändern Sie, wie Ihre Installation läuft, von der Adresse, auf der sie lauscht, bis zum Versand von E-Mails. Eine Installation hält ihre Einstellungen neben der `compose.yaml`. Die Variablen aus [der ersten Tabelle](#einstellungen-in-der-env) gehören in die `.env`, jede andere Einstellung des Gateways in die `compose.override.yaml`:

```yaml title="compose.override.yaml"
services:
  gateway:
    environment:
      KAESO_STREAMS_KEEPALIVE_INTERVAL: 10s
```

Übernehmen Sie eine Änderung mit `docker compose up -d --wait`. Eine Einstellung des Gateways, die nur in der `.env` steht, erreicht das Gateway nie, denn Compose gibt nur die Variablen der ersten Tabelle weiter.

## Einstellungen in der .env

`compose.yaml` liest diese Variablen aus der `.env` und leitet daraus die Datenbank-URLs, die Datei der Hauptschlüssel und die öffentliche URL des Gateways ab.

| Variable | Erforderlich | Legt fest |
| --- | --- | --- |
| `KAESO_DOMAIN` | ja | Die Domain, die Caddy bereitstellt und für die er ein Zertifikat bezieht. Die öffentliche URL ist `https://` und die Domain. |
| `POSTGRES_PASSWORD` | ja | Das Passwort des PostgreSQL-Benutzers `kaeso`, als der sich das Gateway anmeldet. |
| `POSTGRES_SUPERUSER_PASSWORD` | ja | Das Passwort des PostgreSQL-Superusers `postgres`. Kaeso verwendet es nie. |
| `CLICKHOUSE_PASSWORD` | ja | Das Passwort des ClickHouse-Benutzers `kaeso`. Compose prüft es auch, wenn das mitgelieferte ClickHouse aus ist. |
| `KAESO_CLICKHOUSE_URL` | nein | Die URL Ihres eigenen ClickHouse, oder leer, um Anfrageprotokolle auszuschalten ([festlegen, wie Anfrageprotokolle gespeichert werden](installation.md#festlegen-wie-anfrageprotokolle-gespeichert-werden)). |
| `VALKEY_PASSWORD` | ja | Das Passwort, das Valkey von jeder Verbindung verlangt. |
| `KAESO_PUBLIC_URL` | nein | Die öffentliche URL, wenn sie nicht `https://` und die Domain ist, etwa hinter Ihrem eigenen Proxy. |
| `KAESO_API_URL`, `KAESO_PUBLIC_URL_SERVES_API` | nein | Die Adresse der Modell-API, wenn sie einen eigenen Hostnamen hat, und `false`, um sie nur dort bereitzustellen ([eigener Hostname](domains-and-tls.md#eigener-hostname-für-die-modell-api)). |
| `KAESO_SMTP_HOST`, `KAESO_SMTP_PORT`, `KAESO_SMTP_TLS`, `KAESO_SMTP_USER`, `KAESO_SMTP_PASSWORD`, `KAESO_SMTP_FROM` | `KAESO_SMTP_HOST`, sofern E-Mails nicht nur protokolliert werden | Wie das Gateway E-Mails sendet ([E-Mail](#e-mail)). |
| `KAESO_MAIL_TRANSPORT` | nein | `log`, um E-Mails nur zu protokollieren statt sie zu senden. |
| `KAESO_UPDATER_TOKEN`, `COMPOSE_PROFILES` | nein | Das Token, das Gateway und Updater teilen, und `updater`, um den Updater zu starten ([Der Updater](upgrades.md#der-updater)). |
| `KAESO_DIR` | mit dem Updater | Der Ordner der Installation, der einzige, aus dem Docker-Proxy und -Filter des Updaters Bind-Mounts erlauben. |
| `DOCKER_SOCKET` | nein | Der Pfad des Docker-Sockets für den Updater, wenn er nicht `/var/run/docker.sock` ist. |
| `KAESO_SEARCH_ENGINES` | nein | `true`, damit Suchmaschinen und KI-Crawler die Anmeldeseite indexieren dürfen; `false`, der Standard, hält die ganze Installation von ihnen fern. Compose gibt sie an das Gateway und die Konsole weiter ([Suchmaschinen](#suchmaschinen)). |
| `KAESO_TRUSTED_PROXIES` | nein | Die Netze von Proxys, deren `X-Forwarded-For` das Gateway vertraut, standardmäßig `127.0.0.0/8,::1/128` und `EDGE_SUBNET`. Setzen Sie es auf die Adresse Ihres eigenen Proxys ([eigener Reverse Proxy](domains-and-tls.md#eigenen-reverse-proxy-verwenden)). |
| `EDGE_SUBNET` | nein | Das Subnetz des Netzwerks `edge`, standardmäßig `172.30.83.0/24`, dessen `X-Forwarded-For` das Gateway glaubt, und der einzige Bereich, den der Docker-Filter des Updaters einem neuen Netzwerk erlaubt. Ändern Sie es, wenn der Server diesen Bereich schon nutzt. |
| `GATEWAY_REPLICAS` | nein | Wie viele Gateways laufen, standardmäßig `1`; Caddy verteilt die Anfragen auf sie ([mehrere Gateways](scaling.md)). |
| `CADDY_MEMORY`, `GATEWAY_MEMORY`, … und `CADDY_PIDS`, `GATEWAY_PIDS`, …, `VALKEY_MAXMEMORY` | nein | Die Speicher- und Prozessgrenzen der Dienste und der Speicher, in dem Valkey seine Daten hält ([Container-Grenzen](#container-grenzen)). |

Verwenden Sie in den Passwörtern nur Buchstaben und Ziffern, wie `openssl rand -hex` sie schreibt, denn sie stehen in Verbindungs-URLs. PostgreSQL behält die Passwörter, die es beim Anlegen seines Volumes hatte; ändern Sie `POSTGRES_PASSWORD` später, sperrt das das Gateway aus. ClickHouse und Valkey übernehmen ihr Passwort bei jedem Start aus der `.env`.

## Container-Grenzen

Jeder Dienst in `compose.yaml` hat eine Speicher- und eine Prozessgrenze. Die Standardwerte passen zum [kleinsten Server](requirements.md#server); erhöhen Sie einen Wert in der `.env`, wenn ein Dienst mehr braucht:

| Dienst | Speicher | Prozesse |
| --- | --- | --- |
| `caddy` | `CADDY_MEMORY`, `512m` | `CADDY_PIDS`, `256` |
| `gateway` | `GATEWAY_MEMORY`, `2g` | `GATEWAY_PIDS`, `1024` |
| `console` | `CONSOLE_MEMORY`, `256m` | `CONSOLE_PIDS`, `128` |
| `postgres` | `POSTGRES_MEMORY`, `2g` | `POSTGRES_PIDS`, `512` |
| `clickhouse` | `CLICKHOUSE_MEMORY`, `4g` | `CLICKHOUSE_PIDS`, `4096` |
| `valkey` | `VALKEY_MEMORY`, `1g` | `VALKEY_PIDS`, `128` |
| `updater` | `UPDATER_MEMORY`, `256m` | `UPDATER_PIDS`, `128` |
| `docker-proxy` | `DOCKER_PROXY_MEMORY`, `128m` | `DOCKER_PROXY_PIDS`, `64` |
| `docker-filter` | `DOCKER_FILTER_MEMORY`, `64m` | `DOCKER_FILTER_PIDS`, `64` |

Speicher nimmt die Einheiten von Docker, etwa `768m` oder `3g`. Docker beendet einen Dienst, der seine Speichergrenze erreicht, und startet ihn neu. ClickHouse richtet seinen Speicherverbrauch selbst an der Grenze aus. PostgreSQL gibt ein Viertel seiner Grenze den Shared Buffers und plant mit drei Vierteln als Cache.

Valkey hält seine Daten innerhalb von `VALKEY_MAXMEMORY`, standardmäßig `512mb`, was unter `VALKEY_MEMORY` bleibt, damit Valkey nie wegen Speicher beendet wird. Es verdrängt nie einen Schlüssel, um Platz zu schaffen, sodass kein Raten- oder Budgetzähler unbemerkt verschwindet.

Ist Valkey voll, lehnt es neue Schlüssel ab. Bis wieder Platz ist, liest das Gateway aus PostgreSQL statt aus seinem Cache. Es lässt Anfragen unter Ratenlimits und weichen Budgets durch und antwortet unter harten Budgets mit `503`. Den meisten Speicher von Valkey belegt die [Kontinuität des Reasonings](#kontinuität-des-reasonings), die `continuity.reasoning_ttl` begrenzt.

Docker rotiert das Log jedes Dienstes bei 10 MB und behält fünf Dateien.

## Wie das Gateway Einstellungen liest

- **Umgebungsvariablen.** Jede Einstellung hat eine, etwa `KAESO_LOG_LEVEL`. Eine leere Variable gilt als nicht gesetzt.
- **Eine TOML-Datei.** `KAESO_CONFIG=/etc/kaeso/kaeso.toml` liest Einstellungen aus einer Datei, mit den TOML-Schlüsseln unten; eine leere `KAESO_CONFIG` liest keine. Eine Umgebungsvariable hat Vorrang vor der Datei, und ein Schlüssel, der keine Einstellung ist, ist ein Fehler. [`kaeso.example.toml`](https://github.com/logicplanes/kaeso/releases/latest/download/kaeso.example.toml) setzt jede Einstellung außer den Secrets.
- **Secrets aus Dateien.** Jedes Secret kann stattdessen aus der Datei kommen, die `<VARIABLE>_FILE` nennt, etwa `KAESO_MASTER_KEYS_FILE=/run/secrets/master_keys`. Ein abschließender Zeilenumbruch wird ignoriert, und beides zugleich zu setzen ist ein Fehler.
- **Beim Start geprüft.** Fehlt eine Einstellung oder ist sie ungültig, startet das Gateway nicht. Seine Meldung nennt die Einstellung und gibt nie ein Secret aus. `kaeso-instance config check` führt dieselben Prüfungen aus, ohne es zu starten ([Das Gateway startet immer wieder neu](troubleshooting.md#das-gateway-startet-immer-wieder-neu)). Eine `KAESO_`-Variable, die keine Einstellung benennt, wird mit einer Warnung im Log ignoriert.

| Typ | Werte |
| --- | --- |
| Text | Text, URLs, Adressen (`0.0.0.0:8080`), Dauern aus ganzen Zahlen mit Einheit (`250ms`, `10s`, `5m`, `24h`, `2d` oder kombiniert `1h 30m`), Größen (`32MiB`, `1MB` oder eine Anzahl Bytes) und die aufgeführten Auswahlwerte |
| Bool | `true` oder `false`; auch `1` und `0`, `yes` und `no`, `on` und `off` |
| Ganzzahl | Eine ganze Zahl, null oder größer |

## Einstellungen

Jede Einstellung des Gateways, gruppiert danach, was sie steuert. Jeder Eintrag heißt wie seine Umgebungsvariable, und die Zeile darunter nennt den TOML-Schlüssel, den Typ und den Standardwert.

### Adressen

#### `KAESO_LISTEN`

`listen` · Text · Standard `0.0.0.0:8080`

Adresse der Modell-API, der Platform API und der Health-Checks.

#### `KAESO_METRICS_LISTEN`

`metrics_listen` · Text · Standard `127.0.0.1:9100`

Adresse der Prometheus-Metriken. Nie öffentlich weiterleiten. Das Gateway-Image setzt `0.0.0.0:9100`, damit ein aus dem Container veröffentlichter Port sie erreicht; [Zustand und Metriken](monitoring.md#metriken) zeigt, wie.

#### `KAESO_PUBLIC_URL`

`public_url` · Text · erforderlich

Die Adresse, die Personen und Apps verwenden, etwa `https://kaeso.example.com`, ohne Pfad. Sie muss `https` sein, außer `http` auf einer Loopback-Adresse für die Entwicklung.

#### `KAESO_API_URL`

`api_url` · Text

Die Adresse, die Apps für die Modell-API verwenden, wenn sie einen eigenen Hostnamen hat, etwa `https://llm.example.com`; dieser Hostname beantwortet dann nur `/v1`, `/v1beta` und `/v2`. Es gelten die Regeln von `KAESO_PUBLIC_URL`, und der Hostname muss ein anderer sein: Ein anderer Port genügt nicht. Die öffentliche URL selbst gilt als nicht gesetzt ([eigener Hostname](domains-and-tls.md#eigener-hostname-für-die-modell-api)).

#### `KAESO_PUBLIC_URL_SERVES_API`

`public_url_serves_api` · Bool · Standard `true`

Ob die öffentliche URL die Modell-API neben `KAESO_API_URL` weiter beantwortet. Ausgeschaltet bekommen Anfragen dort den Status 421 mit der richtigen Adresse, im Format der API, die sie aufrufen. Ohne `KAESO_API_URL` startet das Gateway damit nicht.

#### `KAESO_TRUSTED_PROXIES`

`trusted_proxies` · Text · Standard `127.0.0.0/8,::1/128`

Kommagetrennte Netze von Proxys, deren `X-Forwarded-For` das Gateway vertraut. `trusted_proxies = ""` in der TOML-Datei vertraut keinem; eine leere Variable behält den Standard.

#### `KAESO_SHUTDOWN_GRACE`

`shutdown_grace` · Text · Standard `30s`

Wie lange laufende Anfragen und Streams nach dem Signal zum Beenden noch laufen dürfen. Was dann noch offen ist, endet mit 503 und wird abgerechnet und protokolliert. Compose gibt dem Gateway 75 Sekunden zum Beenden; wenn Sie diesen Wert erhöhen, erhöhen Sie `stop_grace_period` des Dienstes `gateway` in `compose.override.yaml` um ebenso viel. Auf einer eigenen Plattform geben Sie ihm mindestens 45 Sekunden mehr als diesen Wert: Ein Gateway, das früher beendet wird, kann nicht festhalten, was die abgebrochenen Anfragen gekostet haben. Bekommt ein Gateway das Signal beim Start, schließt es laufende PostgreSQL-Migrationen ab und beendet sich.

Für Realtime-Sitzungen gilt dieselbe Zeit. Bedient bereits ein anderes Gateway die Anfragen, sagt `SIGUSR1` statt `SIGTERM` einem Gateway, dass es übergeben soll: Es nimmt ebenfalls keine neuen Anfragen an, aber offene Anfragen, Streams und Sitzungen haben 10 Minuten, oder diese Einstellung, wenn sie länger ist. Ein `SIGTERM` danach beginnt die übliche Zeit.

#### `KAESO_SERVER_HEADER_READ_TIMEOUT`

`server.header_read_timeout` · Text · Standard `30s`

Wie lange ein Client für die Header seiner ersten Anfrage auf einer Verbindung brauchen darf; 1s bis 10m. So lange darf eine Verbindung auch zwischen Anfragen ruhen, sobald mehr als die Hälfte von [`KAESO_SERVER_MAX_CONNECTIONS`](#kaeso_server_max_connections) belegt ist. Eine laufende Antwort bricht es nie ab. Die AWS-Vorlage und, mit ingress-nginx, das Helm-Chart setzen den Wert höher als das Idle-Timeout ihres Load Balancers.

#### `KAESO_SERVER_IDLE_TIMEOUT`

`server.idle_timeout` · Text · Standard `620s`

Wie lange eine Verbindung zwischen zwei Anfragen ruhen darf, solange mindestens die Hälfte der Verbindungen des Gateways frei ist; 1s bis 24h. Ein Wert unter `KAESO_SERVER_HEADER_READ_TIMEOUT` zählt wie dieser. Ist nur `KAESO_SERVER_HEADER_READ_TIMEOUT` gesetzt, enden ruhende Verbindungen nach dessen Wert statt nach dem Standard; wer ihn aus einem anderen Grund gesetzt hat und hinter einem Load Balancer läuft, sollte daher auch diesen setzen.

Ein vorgeschalteter Proxy oder Load Balancer muss seine ruhenden Verbindungen zuerst aufgeben, sonst beantwortet er eine Anfrage, die er gerade auf einer davon gesendet hat, mit 502. Der Standard ist länger, als nginx (60 Sekunden), Traefik (90 Sekunden) und die Load Balancer von Google Cloud (600 Sekunden) ihre behalten. Envoy behält sie ohne andere Angabe eine Stunde lang, ein darauf gebautes Ingress womöglich auch: Setzen Sie dort `3620s`, oder verkürzen Sie dessen Idle-Timeout.

#### `KAESO_SERVER_BODY_READ_TIMEOUT`

`server.body_read_timeout` · Text · Standard `30s`

Wie lange das Gateway auf den nächsten Teil eines Anfrage-Bodys wartet, bevor es die Anfrage mit 400 ablehnt; 1s bis 10m.

#### `KAESO_SERVER_BODY_READ_DEADLINE`

`server.body_read_deadline` · Text · Standard `60s`

Wie lange das Gateway auf einen ganzen Anfrage-Body wartet, wie gleichmäßig seine Teile auch ankommen, bevor es die Anfrage mit 400 ablehnt; 1s bis 1h. Ein Body von 32 MiB, die Standardgrenze der Modell-API, kommt bei 4,5 Mbit/s rechtzeitig an; erhöhen Sie den Wert für Apps mit langsameren Verbindungen.

#### `KAESO_SERVER_MAX_CONNECTIONS`

`server.max_connections` · Ganzzahl · Standard `4096`

Verbindungen, die das Gateway gleichzeitig bedient, von Apps oder einem vorgeschalteten Proxy. Bis zu 4.096 weitere warten in der Warteschlange des Betriebssystems, bis eine schließt, weniger, wo `net.core.somaxconn` niedriger ist, wie ab Werk vor Linux 5.4. Für eine App, die wartet, sieht es wie eine langsame Antwort aus. Darüber hinaus dauert schon das Verbinden Sekunden, da das System des Clients es erneut versucht. Jeder offene Stream hält zusätzlich eine Verbindung zu seinem Anbieter, daher hebt das Gateway beim Start seine Grenze für offene Dateien so weit an, wie das System erlaubt, und warnt, wenn sie unter dem Doppelten dieser Zahl plus 4.352 bleibt. `kaeso_connections_open` im Vergleich zu `kaeso_connections_max` zeigt, wie nah ein Gateway daran ist ([Metriken](monitoring.md#metriken)).

Auf einer Loopback-Adresse mit `http`, etwa `http://localhost:8080`, kommt das Sitzungscookie ohne `Secure` und ohne das Präfix `__Host-` aus, sodass die Konsole auf Ihrem Rechner über einfaches HTTP funktioniert.

### Browser-Apps

#### `KAESO_CORS_ALLOWED_ORIGINS`

`cors.allowed_origins` · Text

Kommagetrennte Origins von Web-Apps, die die Modell-API aus dem Browser aufrufen dürfen, etwa `https://app.example.com,http://localhost:5173`. Nur diese erhalten CORS-Header, nur unter `/v1`, `/v1beta` und `/v2`, und mit `*` startet das Gateway nicht.

#### `KAESO_CORS_ALLOWED_HEADERS`

`cors.allowed_headers` · Text

Kommagetrennte Header-Namen, die Browser-Apps auf diesen Origins zusätzlich zu denen der SDKs senden dürfen, etwa `x-plan` für eine [Alias-Route](../concepts/alias-routes.md), die danach leitet. Namen werden kleingeschrieben; `*`, ein Name, der kein Header-Name ist, `cookie`, `forwarded` und `x-forwarded-…` stoppen das Gateway beim Start.

Ohne diese Einstellung sendet Kaeso keine CORS-Header. Die [Modell-API](../api/model-api.md) erklärt, wie eine Browser-App Kaeso aufruft.

### Datenbanken

#### `KAESO_POSTGRES_URL`

`postgres.url` · Text · Secret · erforderlich

Verbindungs-URL für PostgreSQL.

#### `KAESO_POSTGRES_POOL_SIZE`

`postgres.pool_size` · Ganzzahl · Standard `20`

Größe des PostgreSQL-Verbindungspools jeder Gateway-Instanz, mindestens 1. Der Pool öffnet eine Verbindung, wenn er sie braucht, und schließt nicht mehr benötigte innerhalb von etwa einer Minute, bis auf drei. Eine weitere Verbindung neben dem Pool hält die Sperren der Hintergrundjobs; wird sie nach 30 Minuten ersetzt, sind es für eine Weile zwei. `max_connections` von PostgreSQL muss beides für jede Instanz abdecken, und während eines Updates, bei dem altes und neues Gateway [nebeneinander laufen](upgrades.md#was-der-updater-darf), das Doppelte.

#### `KAESO_POSTGRES_TCP_KEEPALIVE`

`postgres.tcp_keepalive` · Text · Standard `0`

Wie lange eine PostgreSQL-Verbindung still sein darf, bevor das Gateway TCP-Keepalive-Proben sendet, danach eine in jedem solchen Abstand; 1s bis 1h oder `0` für keine. Für PostgreSQL mit Failover passt `10s` ([mehrere Gateways](scaling.md#bei-einem-postgresql-failover)).

#### `KAESO_POSTGRES_TCP_USER_TIMEOUT`

`postgres.tcp_user_timeout` · Text · Standard `0`

Wie lange Daten oder Keepalive-Proben, die das Gateway an PostgreSQL gesendet hat, unbeantwortet bleiben dürfen, bevor es die Verbindung schließt; 1s bis 1h oder `0` für die Grenze des Systems, etwa 15 Minuten. Eine lange Anweisung auf einem Server, der antwortet, bricht es nie ab; für PostgreSQL mit Failover passen `30s`.

#### `KAESO_CLICKHOUSE_URL`

`clickhouse.url` · Text · Secret

HTTP-URL für ClickHouse mit Benutzer und Passwort, etwa `http://kaeso:secret@clickhouse:8123`. Nicht gesetzt oder leer schaltet die Anfrageprotokolle aus.

#### `KAESO_CLICKHOUSE_DATABASE`

`clickhouse.database` · Text · Standard `kaeso`

ClickHouse-Datenbank für die Anfrageprotokolle, aus Buchstaben, Ziffern und `_`. Das Gateway legt sie an, wenn sie fehlt.

#### `KAESO_CLICKHOUSE_READ_TIMEOUT`

`clickhouse.read_timeout` · Text · Standard `120s`

Wie lange ein Lesen der Anfrageprotokolle oder ihrer Auswertungen auf ClickHouse wartet, bevor es scheitert; 1s bis 1h. Ein ClickHouse, das nicht mehr antwortet, hält dann keine Anfrage der Konsole dauerhaft fest. Erhöhen Sie den Wert, wenn lange Auswertungszeiträume auf einer großen Installation mehr Zeit brauchen.

#### `KAESO_VALKEY_URL`

`valkey.url` · Text · Secret · erforderlich

URL für Valkey (oder Redis) mit dem Passwort, etwa `redis://:secret@valkey:6379`.

#### `KAESO_VALKEY_KEY_PREFIX`

`valkey.key_prefix` · Text · Standard `kaeso:`

Präfix aller Valkey-Schlüssel und -Kanäle, um eine Valkey-Instanz zwischen Installationen zu teilen, die einander vertrauen.

#### `KAESO_VALKEY_CA`

`valkey.ca` · Text

PEM der Stelle, die das Zertifikat des Valkey-Servers signiert hat, für eine `rediss://`-URL mit privater Stelle, wie sie eine verwaltete Datenbank oft hat.

Das Gateway prüft eine PostgreSQL-Verbindung aus dem Pool vor jeder Nutzung, höchstens 2 Sekunden lang. Eine, die nicht antwortet, wie nach einem Failover, der die Verbindungen des alten Servers hängen ließ, schließt es zusammen mit jeder Verbindung, die vor ihr geöffnet wurde, und die Anfrage bekommt eine neue Verbindung: Sie wartet diese 2 Sekunden einmal, statt zu scheitern. Verbindungen werden nach 30 Minuten ersetzt, sodass ein Gateway die neue Adresse eines Servers erreicht. Bricht die Verbindung ab, während eine Anfrage liest, wer angemeldet ist oder was er in einer Organisation darf, liest das Gateway noch einmal auf einer anderen Verbindung; einen Schreibvorgang sendet es nie zweimal, da PostgreSQL ihn ausgeführt haben kann, bevor die Antwort verloren ging.

Nach einem Failover kann der alte Primary als Standby zurückkommen, der antwortet, aber keine Schreibvorgänge annimmt. Das Gateway behält keine neue Verbindung zu einem Server, dessen `transaction_read_only` `on` ist: Eine Anfrage wartet bis zu 5 Sekunden auf einen, der Schreibvorgänge annimmt, und bekommt dann eine 503. Der erste Schreibvorgang, den PostgreSQL als schreibgeschützt ablehnt, bekommt ebenfalls eine 503. Sobald ein Schreibvorgang abgelehnt wird oder eine neue Verbindung den Server schreibgeschützt vorfindet, ersetzt das Gateway jede zuvor geöffnete Verbindung, sodass die nächsten Schreibvorgänge den neuen Primary erreichen, sobald seine Adresse es tut.

Verschwindet der Host oder das Netz eines Servers, während eine Anweisung läuft, kommt nichts mehr, nicht einmal ein Fehler, und standardmäßig wartet die Anweisung dauerhaft. Sind `KAESO_POSTGRES_TCP_KEEPALIVE` und `KAESO_POSTGRES_TCP_USER_TIMEOUT` gesetzt, etwa auf `10s` und `30s`, beendet TCP diese Verbindung nach dem User-Timeout, und die Anfrage bekommt eine 503. Schalten Sie beide ein, wo PostgreSQL auf einen anderen Host umschaltet. Standardmäßig sind sie aus, weil sie jede Anweisung etwas kosten. Das Gateway öffnet dann jede PostgreSQL-Verbindung selbst und reicht sie über einen Socket im Speicher an seine Datenbankbibliothek weiter. Mit PostgreSQL auf demselben Host waren das gemessen etwa 75 bis 160 Mikrosekunden mehr je Roundtrip und unter Last die Hälfte der Anweisungen pro Sekunde. Eine Modellanfrage erreicht PostgreSQL selten, daher tragen vor allem die Konsole und die Hintergrundjobs diese Kosten. Hinter PgBouncer oder einem anderen Proxy sehen die Timeouts nur den Proxy und beenden eine Verbindung deshalb nur, wenn der Proxy selbst verschwindet. Beide gelten unter Linux, wo Kaesos Images laufen; ein für macOS oder Windows gebautes Gateway ignoriert sie.

### Hauptschlüssel

#### `KAESO_MASTER_KEYS`

`master_keys` · Text · Secret · erforderlich

Hauptschlüssel als `id:base64,…`, der aktive zuerst. `kaeso-instance master-key generate` erzeugt einen ([Backups und Hauptschlüssel](backups.md)).

#### `KAESO_SETUP_EMAIL`

`setup.email` · Text

Solange kein Benutzer existiert, sendet jeder Start des Gateways den einmaligen Einrichtungslink an diese Adresse, für Installationen ohne Shell für `kaeso-instance setup-link`. Jeder gesendete Link gilt, bis die Einrichtung erledigt ist oder `kaeso-instance setup-link` einen neuen ausgibt, auch wenn mehrere Gateways zugleich starten; braucht `mail.transport` `smtp` ([der erste Start](how-it-works.md#der-erste-start)).

### E-Mail

#### `KAESO_SMTP_HOST`

`smtp.host` · Text

SMTP-Server. Erforderlich, außer `mail.transport` ist `log`.

#### `KAESO_SMTP_PORT`

`smtp.port` · Ganzzahl · Standard `587`

SMTP-Port.

#### `KAESO_SMTP_TLS`

`smtp.tls` · Text · Standard `starttls`

`starttls`, `tls` für implizites TLS (meist Port 465) oder `none` nur für einen lokalen Mail-Catcher.

#### `KAESO_SMTP_USER`

`smtp.user` · Text

SMTP-Benutzername, falls der Server einen braucht. Benutzer und Passwort gehören zusammen: Eines allein hält das Gateway beim Start an.

#### `KAESO_SMTP_PASSWORD`

`smtp.password` · Text · Secret

SMTP-Passwort.

#### `KAESO_SMTP_FROM`

`smtp.from` · Text · Standard `Kaeso <kaeso@localhost>`

Absender jeder E-Mail. `compose.yaml` setzt `Kaeso <kaeso@` und Ihre Domain.

#### `KAESO_MAIL_TRANSPORT`

`mail.transport` · Text · Standard `smtp`

`smtp` oder `log`, um nur die Art jeder E-Mail zu protokollieren, nie Empfänger oder Inhalt.

### Anmeldung

Diese Einstellungen schalten Passwörter und Anmeldelinks für die ganze Installation ein oder aus. Die Konsole zeigt sie an, und eine hier abgeschaltete Methode lässt sich dort nicht einschalten. Für Single Sign-on gibt es keine Einstellung der Installation: Es funktioniert für eine Organisation, sobald ihr Admin einen Identitätsanbieter verbindet ([Anmeldung und Single Sign-on](sign-in.md)).

#### `KAESO_AUTH_PASSWORD`

`auth.password` · Bool · Standard `true`

Anmeldung mit E-Mail und Passwort erlauben.

#### `KAESO_AUTH_MAGIC_LINK`

`auth.magic_link` · Bool · Standard `true`

Anmeldung mit einem Link per E-Mail erlauben.

#### `KAESO_AUTH_DEMO_USER`

`auth.demo_user` · Text

Macht die Installation zu einer öffentlichen, schreibgeschützten Demo: die E-Mail-Adresse eines bestehenden Benutzers, als der jeder Besucher angemeldet wird. Jeder Besucher sieht nur seine eigene Sitzung, nichts lässt sich ändern, und die Modell-API und MCP sind aus ([eine öffentliche Demo betreiben](installation.md#eine-öffentliche-demo-betreiben)).

#### `KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS`

`auth.oidc_allow_private_networks` · Bool · Standard `false`

OIDC-Anfragen und das Lesen von SAML-Metadaten an private und Loopback-Adressen erlauben, für einen Identitätsanbieter in Ihrem eigenen Netz. Schalten Sie es nur ein, wo Admins von Organisationen Ihr internes Netz über das Gateway erreichen dürfen. Link-lokale Adressen und Metadaten-Adressen von Clouds wie `169.254.169.254` bleiben gesperrt.

### Rechtliche Seiten

Setzen Sie diese Einstellungen, wenn Ihre Installation öffentlich ist und das Recht am Ort des Betriebs ein Impressum oder eine Datenschutzerklärung verlangt. Die Konsole verlinkt jede gesetzte Seite auf ihren Anmeldeseiten und im Kontomenü, in einem neuen Tab. Ohne sie verlinkt sie keine.

#### `KAESO_LEGAL_IMPRINT_URL`

`legal.imprint_url` · Text

Die `https`-Adresse Ihres Impressums, etwa `https://example.com/imprint`.

#### `KAESO_LEGAL_PRIVACY_URL`

`legal.privacy_url` · Text

Die `https`-Adresse Ihrer Datenschutzerklärung, etwa `https://example.com/privacy`.

### Suchmaschinen

Der Server der Konsole liest diese Einstellung ebenfalls, aus seiner Umgebung. Setzen Sie `KAESO_SEARCH_ENGINES` deshalb für Gateway und Konsole gleichermaßen, nie nur den TOML-Schlüssel, der allein das Gateway erreicht. `compose.yaml` gibt die Variable aus `.env` an beide weiter, das Helm-Chart nimmt `searchEngines`, und jede Plattform-Vorlage setzt sie an einer Stelle ([verwaltete Plattformen](platforms/index.md#was-jeder-weg-beibehält)). [Suchmaschinen](domains-and-tls.md#suchmaschinen) zeigt, was Crawler in beiden Fällen bekommen.

#### `KAESO_SEARCH_ENGINES`

`search_engines` · Bool · Standard `false`

Suchmaschinen und KI-Crawler die Anmeldeseite der Konsole indexieren lassen, und nichts sonst. Aus bitten `robots.txt` und ein `X-Robots-Tag` auf jeder Antwort sie, die ganze Installation draußen zu lassen. Alles außer einem Bool hält Gateway und Konsole beim Start an.

### Fehlgeschlagene Schlüsselprüfungen

#### `KAESO_KEY_FAILURES_PER_ADDRESS`

`key_failures.per_address` · Ganzzahl · Standard `100`

Erlaubte fehlgeschlagene Abfragen von API-Schlüsseln und Access-Tokens von Agenten je Client-Adresse und Zeitfenster, über beide APIs und den MCP-Server zusammen. `0` schaltet die Drosselung ab ([Drosselung von API-Schlüsseln](#drosselung-von-api-schlüsseln)).

#### `KAESO_KEY_FAILURES_WINDOW`

`key_failures.window` · Text · Standard `1m`

Das Zeitfenster von `key_failures.per_address`, 1s bis 1h. Eine gesperrte Adresse wartet höchstens so lange.

### KPMR

Das Gateway hält seine Modelldaten über [KPMR](../kpmr/index.md) aktuell, die Kaeso Provider & Model Registry.

#### `KAESO_KPMR_SYNC`

`kpmr.sync` · Bool · Standard `true`

Die Modelldaten von KPMR abrufen, der Kaeso Provider & Model Registry. Aus für Installationen ohne Internet; dann gilt der eingebaute Snapshot.

#### `KAESO_KPMR_URL`

`kpmr.url` · Text · Standard `https://kpmr.kaeso.app/v1/catalogue`

Woher der KPMR-Katalog kommt, von KPMR oder einem Spiegel: `https`, oder `http` auf localhost; Weiterleitungen müssen auf seinem Host und bei `https` bleiben, höchstens 3.

#### `KAESO_KPMR_INTERVAL`

`kpmr.interval` · Text · Standard `auto`

Wie oft KPMR nach Änderungen gefragt wird: `auto` folgt `refresh_seconds` des Katalogs innerhalb von 1 Minute bis 24 Stunden, oder eine Dauer von mindestens 5 Minuten wie `6h`. Eine kürzere hält das Gateway beim Start an.

#### `KAESO_KPMR_PUBLIC_KEYS`

`kpmr.public_keys` · Text

Kommagetrennte Schlüssel, denen das Gateway neben den eingebauten Schlüsseln von KPMR vertraut, je `<key id>:<base64 Ed25519 public key>` oder `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`; ein Katalog braucht eine gültige Signatur jedes Algorithmus, der unter seiner Schlüssel-ID steht, der ML-DSA-87-Schlüssel von KPMR als `kpmr-2026-10:ml-dsa-87:…` macht diese Signatur also zur Pflicht.

### Wechselkurse

Das Gateway holt die Referenzkurse der Europäischen Zentralbank für [Währungen](../concepts/currencies.md) neben dem US-Dollar. Instanz-Admins schalten den Abruf in der Konsole aus.

#### `KAESO_EXCHANGE_RATES_URL`

`exchange_rates.url` · Text · Standard `https://www.ecb.europa.eu/stats/eurofxref/`

Der Ordner, aus dem die Euro-Referenzkurse der EZB kommen, der der EZB oder ein Spiegel mit `eurofxref-daily.xml` und `eurofxref-hist-90d.xml`: `https`, oder `http` auf localhost, mit `/` am Ende.

### Updates

`updates.channel` und `updates.mode` legen nur die Anfangswerte einer neuen Installation fest. Danach ändern Instanz-Admins sie unter **Einstellungen** › **Instanz** › **Updates**, wo sie auch das Update-Fenster festlegen ([Upgrades](upgrades.md)). `updates.check` gilt bei jeder Prüfung. Ist es aus, fragt das Gateway keinen Release-Server und installiert nichts von selbst.

#### `KAESO_UPDATES_CHECK`

`updates.check` · Bool · Standard `true`

Alle 5 Minuten nach neuen Kaeso-Releases suchen.

#### `KAESO_UPDATES_CHANNEL`

`updates.channel` · Text · Standard `stable`

Die angebotenen Releases: `stable` oder `prerelease`, um auch Vorabversionen zu erhalten.

#### `KAESO_UPDATES_MODE`

`updates.mode` · Text · Standard `automatic`

Wie eine neue Installation Updates über den Updater erhält: `automatic`, im Update-Fenster, oder `manual`, wobei nichts installiert wird, bis ein Instanz-Admin auf **Jetzt aktualisieren** klickt.

#### `KAESO_UPDATES_RELEASES_URL`

`updates.releases_url` · Text · Standard `https://update.kaeso.app/v1/releases.json`

Woher die Liste der Releases kommt: update.kaeso.app oder ein Spiegel, der wie die Releases-API von GitHub antwortet.

#### `KAESO_UPDATES_INSTALLED_WITH`

`updates.installed_with` · Text · Standard `compose`

Wie Kaeso installiert wurde: `compose`, mit dem Installer oder Docker Compose, oder `helm`, das das [Helm-Chart](platforms/kubernetes.md) setzt. Die Seite **Updates** der Konsole zeigt die passenden Befehle.

#### `KAESO_USAGE_REPORT`

`usage_report` · Bool

Der anonyme [Nutzungsbericht](usage-report.md), einmal am Tag nach einer Release-Suche. Nicht gesetzt, wird nichts gesendet, bis ein Instanz-Admin in der Konsole zustimmt; `on` sendet ihn ohne zu fragen, für Installationen, bei denen sich niemand anmeldet; `off` sendet ihn nie und fragt nicht. Mit `updates.check` aus wird er auch nicht gesendet.

#### `KAESO_ANNOUNCEMENTS`

`announcements` · Bool · Standard `true`

Jeder Person einmal beim Öffnen der Konsole zeigen, was die Entwickler von Kaeso ankündigen. Das Gateway holt Ankündigungen nach einer Release-Suche von dem Server, von dem die Liste der Releases kommt, prüft, dass Kaeso sie signiert hat, und liefert ihre Bilder selbst aus, sodass ein Browser niemand anderen fragt. Zurück geht nichts: Niemand erfährt, wer eine gesehen hat. Aus holt keine, ebenso `updates.check` aus. Instanz-Admins schalten sie auch in der Konsole aus.

#### `KAESO_FEEDBACK`

`feedback` · Bool · Standard `true`

**Feedback senden** im Kontomenü der Konsole anbieten; das Gateway leitet jede Nachricht signiert an den Release-Server weiter ([Feedback aus der Konsole](feedback.md)). Aus blendet es aus, ebenso `updates.check` aus. Instanz-Admins schalten es auch in der Konsole aus.

#### `KAESO_UPDATER_URL`

`updater.url` · Text · Standard `http://updater:8081`

Adresse des Updaters.

#### `KAESO_UPDATER_TOKEN`

`updater.token` · Text · Secret

Das Token, das Gateway und Updater teilen, mindestens 32 Zeichen. Ohne es ruft das Gateway den Updater nie auf.

### Aufrufe an Anbieter

#### `KAESO_AWS_AMBIENT_CREDENTIALS`

`aws.ambient_credentials` · Bool · Standard `false`

Instanz-Admins erlauben, Amazon-Bedrock-Schlüssel hinzuzufügen, die sich mit der eigenen AWS-Identität des Gateways anmelden: seiner `AWS_*`-Umgebung, einem Web-Identity-Token, der Container-Rolle auf ECS oder EKS oder der Instanzrolle auf EC2, optional mit einer weiteren angenommenen Rolle. Standardmäßig aus, da ein solcher Schlüssel einer Organisation die Rolle des Gateways überlässt.

#### `KAESO_UPSTREAM_CONNECT_TIMEOUT`

`upstream.connect_timeout` · Text · Standard `10s`

Zeit für den Verbindungsaufbau zu einem Anbieter, TCP und TLS; höchstens 24h.

#### `KAESO_UPSTREAM_REQUEST_TIMEOUT`

`upstream.request_timeout` · Text · Standard `600s`

Gesamtzeit einer Anbieter-Anfrage ohne Streaming; höchstens 24h.

#### `KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT`

`upstream.first_byte_timeout` · Text · Standard `60s`

Streaming: Zeit bis zum ersten Byte des Anbieters; höchstens 24h.

#### `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT`

`upstream.stream_idle_timeout` · Text · Standard `300s`

Streaming: längste Stille zwischen zwei Chunks; höchstens 24h.

Ein Modell im Katalog eines Projekts kann eigene Zeitlimits festlegen ([Modelle und Aliasse](../console/models-and-aliases.md)), und eine Anfrage kann sie mit `kaeso-timeout` verkürzen ([Zeitlimits](../api/model-api.md#zeitlimits)).

Das Gateway ruft Anbieter über den Proxy in `HTTPS_PROXY` auf (oder `HTTP_PROXY` für `http`-Basis-URLs, oder `ALL_PROXY`), wenn seine Umgebung einen setzt, außer für die Hosts in `NO_PROXY`. Der Proxy sieht die Anbieter-Schlüssel von `http`-Aufrufen, verwenden Sie über ihn also `https`-Basis-URLs. Eigene Anbieter sind die Ausnahme: Das Gateway ruft sie direkt auf ([Eigene Anbieter](#eigene-anbieter)).

### Basis-URLs der Anbieter

Die API-Adresse jedes Anbieters, als Text. Ändern Sie eine, um die Anfragen dieses Anbieters über einen Proxy oder an einen regionalen Endpunkt zu senden. Der TOML-Schlüssel ist `providers.<id>.base_url`, etwa `providers.openai.base_url`.

| Anbieter | Variable | Standard |
| --- | --- | --- |
| OpenAI | `KAESO_PROVIDERS_OPENAI_BASE_URL` | `https://api.openai.com` |
| Anthropic | `KAESO_PROVIDERS_ANTHROPIC_BASE_URL` | `https://api.anthropic.com` |
| DeepSeek | `KAESO_PROVIDERS_DEEPSEEK_BASE_URL` | `https://api.deepseek.com` |
| SpaceX | `KAESO_PROVIDERS_XAI_BASE_URL` | `https://api.x.ai` |
| Together AI | `KAESO_PROVIDERS_TOGETHERAI_BASE_URL` | `https://api.together.ai` |
| Groq | `KAESO_PROVIDERS_GROQ_BASE_URL` | `https://api.groq.com/openai` |
| OpenRouter | `KAESO_PROVIDERS_OPENROUTER_BASE_URL` | `https://openrouter.ai/api` |
| OrcaRouter | `KAESO_PROVIDERS_ORCAROUTER_BASE_URL` | `https://api.orcarouter.ai` |
| Mistral | `KAESO_PROVIDERS_MISTRAL_BASE_URL` | `https://api.mistral.ai` |
| Vercel | `KAESO_PROVIDERS_VERCEL_BASE_URL` | `https://ai-gateway.vercel.sh` |
| Cohere | `KAESO_PROVIDERS_COHERE_BASE_URL` | `https://api.cohere.ai/compatibility` |
| Ollama Cloud | `KAESO_PROVIDERS_OLLAMA_CLOUD_BASE_URL` | `https://ollama.com` |
| Moonshot | `KAESO_PROVIDERS_MOONSHOTAI_BASE_URL` | `https://api.moonshot.ai` |
| QwenCloud | `KAESO_PROVIDERS_ALIBABA_BASE_URL` | `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode` |
| Cerebras | `KAESO_PROVIDERS_CEREBRAS_BASE_URL` | `https://api.cerebras.ai` |
| Z.ai | `KAESO_PROVIDERS_ZAI_BASE_URL` | `https://api.z.ai/api/anthropic` |
| MiniMax | `KAESO_PROVIDERS_MINIMAX_BASE_URL` | `https://api.minimax.io/anthropic` |
| ElevenLabs | `KAESO_PROVIDERS_ELEVENLABS_BASE_URL` | `https://api.elevenlabs.io` |
| Google AI Studio | `KAESO_PROVIDERS_GOOGLE_BASE_URL` | `https://generativelanguage.googleapis.com` |
| Gemini Enterprise Agent Platform | `KAESO_PROVIDERS_GEMINI_AGENT_PLATFORM_BASE_URL` | `https://aiplatform.googleapis.com` |
| Fireworks AI | `KAESO_PROVIDERS_FIREWORKS_AI_BASE_URL` | `https://api.fireworks.ai/inference` |
| Nebius Token Factory | `KAESO_PROVIDERS_NEBIUS_BASE_URL` | `https://api.tokenfactory.nebius.com` |
| SambaNova | `KAESO_PROVIDERS_SAMBANOVA_BASE_URL` | `https://api.sambanova.ai` |
| Scaleway | `KAESO_PROVIDERS_SCALEWAY_BASE_URL` | `https://api.scaleway.ai` |
| Hugging Face | `KAESO_PROVIDERS_HUGGINGFACE_BASE_URL` | `https://router.huggingface.co` |
| NVIDIA | `KAESO_PROVIDERS_NVIDIA_BASE_URL` | `https://integrate.api.nvidia.com` |
| Baseten | `KAESO_PROVIDERS_BASETEN_BASE_URL` | `https://inference.baseten.co` |
| SiliconFlow | `KAESO_PROVIDERS_SILICONFLOW_BASE_URL` | `https://api.siliconflow.com` |
| Standard Compute | `KAESO_PROVIDERS_STANDARDCOMPUTE_BASE_URL` | `https://api.stdcmpt.com` |
| Cloudflare AI Gateway | `KAESO_PROVIDERS_CLOUDFLARE_AI_GATEWAY_BASE_URL` | `https://api.cloudflare.com` |
| Perplexity | `KAESO_PROVIDERS_PERPLEXITY_BASE_URL` | `https://api.perplexity.ai` |
| TypeSafe | `KAESO_PROVIDERS_TYPESAFE_BASE_URL` | `https://api.typesafe.ai` |
| DeepInfra | `KAESO_PROVIDERS_DEEPINFRA_BASE_URL` | `https://api.deepinfra.com` |
| Upstage | `KAESO_PROVIDERS_UPSTAGE_BASE_URL` | `https://api.upstage.ai` |
| IONOS AI Model Hub | `KAESO_PROVIDERS_IONOS_BASE_URL` | `https://openai.inference.de-txl.ionos.com` |
| Novita AI | `KAESO_PROVIDERS_NOVITA_AI_BASE_URL` | `https://api.novita.ai/openai` |
| Volcengine Ark | `KAESO_PROVIDERS_VOLCENGINE_BASE_URL` | `https://ark.cn-beijing.volces.com/api/v3` |
| OVHcloud AI Endpoints | `KAESO_PROVIDERS_OVHCLOUD_BASE_URL` | `https://oai.endpoints.kepler.ai.cloud.ovh.net` |
| StepFun | `KAESO_PROVIDERS_STEPFUN_AI_BASE_URL` | `https://api.stepfun.ai` |
| Tencent TokenHub | `KAESO_PROVIDERS_TENCENT_TOKENHUB_BASE_URL` | `https://tokenhub.tencentmaas.com` |
| Venice | `KAESO_PROVIDERS_VENICE_BASE_URL` | `https://api.venice.ai/api` |
| Amazon Bedrock | `KAESO_PROVIDERS_AMAZON_BEDROCK_BASE_URL` | `https://bedrock-runtime.us-east-1.amazonaws.com` |
| Azure | `KAESO_PROVIDERS_AZURE_BASE_URL` | `https://openai.azure.com` |
| Voyage AI | `KAESO_PROVIDERS_VOYAGE_BASE_URL` | `https://ai.mongodb.com` |
| Jina AI | `KAESO_PROVIDERS_JINA_BASE_URL` | `https://api.jina.ai` |
| fal | `KAESO_PROVIDERS_FAL_BASE_URL` | `https://queue.fal.run` |
| Replicate | `KAESO_PROVIDERS_REPLICATE_BASE_URL` | `https://api.replicate.com` |
| Deepgram | `KAESO_PROVIDERS_DEEPGRAM_BASE_URL` | `https://api.deepgram.com` |
| Cartesia | `KAESO_PROVIDERS_CARTESIA_BASE_URL` | `https://api.cartesia.ai` |
| Baidu Qianfan | `KAESO_PROVIDERS_QIANFAN_BASE_URL` | `https://qianfan.baidubce.com/v2` |
| AssemblyAI | `KAESO_PROVIDERS_ASSEMBLYAI_BASE_URL` | `https://sync.assemblyai.com` |
| DigitalOcean | `KAESO_PROVIDERS_DIGITALOCEAN_BASE_URL` | `https://inference.do-ai.run` |
| Hetzner | `KAESO_PROVIDERS_HETZNER_BASE_URL` | `https://inference.hetzner.com` |

Die Basis-URL von Azure wirkt anders: `KAESO_PROVIDERS_AZURE_BASE_URL` legt fest, wohin Kaeso jede Azure-Anfrage statt an den Ressourcen-Endpunkt des Schlüssels schickt, etwa an ein API-Gateway vor Azure. Solange der Standard gilt, ignoriert Kaeso sie.

### Eigene Anbieter

#### `KAESO_CUSTOM_PROVIDERS_ENABLED`

`custom_providers.enabled` · Bool · Standard `true`

Organisations-Admins dürfen eigene Anbieter hinzufügen, etwa ein selbst betriebenes vLLM oder einen internen Proxy ([Eigene Anbieter](../console/custom-providers.md)). `false` lehnt Anfragen an die hinzugefügten ab und behält sie.

#### `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`

`custom_providers.allowed_networks` · Text

Kommagetrennte private, Loopback- oder andere nicht öffentliche Netze, die eigene Anbieter erreichen dürfen, etwa `10.0.0.0/8` oder `127.0.0.1/32`. Reines `http` erreicht nur diese.

Die Basis-URL eines eigenen Anbieters wählt ein Organisations-Admin, also überwacht das Gateway, wohin es sich verbindet. Für jede Verbindung löst es den Namen des Hosts auf und prüft jede Adresse. Private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen lehnt es ab, außer `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` nennt ihr Netz. Löst ein Name später zu einer anderen Adresse auf, wird sie bei der nächsten Verbindung erneut geprüft. Link-Local- und Cloud-Metadaten-Adressen wie `169.254.169.254` bleiben abgelehnt, auch wenn ein genanntes Netz sie umfasst.

### MCP-Server

#### `KAESO_MCP_SERVERS_ALLOWED_NETWORKS`

`mcp_servers.allowed_networks` · Text

Kommagetrennte private, Loopback- oder andere nicht öffentliche Netze, in denen MCP-Server erreicht werden dürfen, etwa `10.0.0.0/8`. Reines `http` erreicht nur diese.

#### `KAESO_MCP_SERVERS_SYNC_INTERVAL`

`mcp_servers.sync_interval` · Text · Standard `15m`

Wie oft das Gateway jeden MCP-Server nach seinen Tools fragt, um neue, geänderte und entfernte zu finden. Mindestens eine Minute: Ein kürzeres Intervall hält das Gateway beim Start an.

#### `KAESO_MCP_PORTAL_RESPONSE_LIMIT`

`mcp_portal.response_limit` · Text · Standard `4MiB`

Größte Antwort auf einen Tool-Aufruf, die das MCP-Portal eines Projekts weitergibt. Eine größere beendet den Aufruf mit einem Fehler.

#### `KAESO_MCP_PORTAL_CALL_TIMEOUT`

`mcp_portal.call_timeout` · Text · Standard `60s`

Wie lange das MCP-Portal eines Projekts darauf wartet, dass ein MCP-Server einen Tool-Aufruf beendet. 1s bis 1h.

Die Adresse eines MCP-Servers wählt ein Organisations-Admin, also überwacht das Gateway sie wie die eines eigenen Anbieters: Jede Verbindung, auch Anmelde- und Metadaten-Anfragen, prüft es nach der DNS-Auflösung, und private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen lehnt es ab, außer `KAESO_MCP_SERVERS_ALLOWED_NETWORKS` nennt ihr Netz. Weiterleitungen folgt es nie. Link-Local- und Cloud-Metadaten-Adressen bleiben abgelehnt, auch wenn ein genanntes Netz sie umfasst.

Das Gateway folgt außerdem keinen Weiterleitungen eines eigenen Anbieters und ruft ihn ohne den Proxy in `HTTPS_PROXY` auf, weil ein Proxy den Namen an diesen Prüfungen vorbei auflösen würde. Erlauben Sie ein Netz nur, wo jeder Organisations-Admin die Server darin über das Gateway erreichen darf. Für ein vLLM auf demselben Host wie die Container des Gateways nennen Sie das Docker-Netz, etwa `172.16.0.0/12`.

### Webhooks

#### `KAESO_WEBHOOKS_ALLOWED_NETWORKS`

`webhooks.allowed_networks` · Text

Durch Kommas getrennte private, Loopback- oder andere nicht öffentliche Netze, an die [Webhooks](../console/webhooks.md) zustellen dürfen, etwa `10.20.0.0/16`, über `http` oder `https`. Andere Webhooks brauchen eine öffentliche `https`-Adresse.

Die Adresse eines Webhooks wählt ein Admin der Organisation, daher schützt das Gateway sie wie die eines MCP-Servers: Jede Verbindung wird nach der DNS-Auflösung geprüft, private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen werden abgelehnt, außer ein aufgeführtes Netz deckt sie ab, und Link-Local- und Cloud-Metadaten-Adressen bleiben auch dann abgelehnt. Zustellungen gehen ohne den Proxy in `HTTPS_PROXY` und folgen keinen Weiterleitungen.

### Guardrails

#### `KAESO_GUARDRAILS_ALLOWED_NETWORKS`

`guardrails.allowed_networks` · Text

Kommagetrennte private, Loopback- oder andere nicht öffentliche Netze, in denen [Guardrails](../console/guardrails.md) erreichbar sein dürfen, etwa `10.0.0.0/8`. Einfaches `http` erreicht nur diese.

Die Adresse einer Guardrail wählt ein Organisations-Admin, deshalb schützt das Gateway sie wie die eines MCP-Servers: Jede Verbindung wird nach der DNS-Auflösung geprüft, private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen werden abgelehnt, sofern `KAESO_GUARDRAILS_ALLOWED_NETWORKS` ihr Netz nicht nennt, und Weiterleitungen werden nie befolgt.

### Streams an Apps

#### `KAESO_STREAMS_KEEPALIVE_INTERVAL`

`streams.keepalive_interval` · Text · Standard `15s`

Nach so langer Zeit ohne Ausgabe ein Keepalive in einen offenen Stream schreiben, damit Proxys die Verbindung halten ([Lange Streams](domains-and-tls.md#lange-streams)). `0s` schaltet diese ab; Keepalives anstelle von Inhalten, die das Format der App nicht zeigen kann, kommen weiterhin ([Streaming](../api/model-api.md#streaming)). Sonst 1s bis 300s.

#### `KAESO_STREAMS_MAX_DURATION`

`streams.max_duration` · Text · Standard `0s`

Wie lange eine gestreamte Antwort höchstens laufen darf, bevor das Gateway sie mit einem Fehler-Event beendet. `0s` setzt keine Grenze.

#### `KAESO_STREAMS_MAX_BYTES`

`streams.max_bytes` · Text · Standard `0`

Wie viele Bytes, etwa `64MiB`, eine gestreamte Antwort höchstens an die App schreiben darf, bevor das Gateway sie mit einem Fehler-Event beendet. `0` setzt keine Grenze.

### Kontinuität des Reasonings

#### `KAESO_CONTINUITY_REASONING_TTL`

`continuity.reasoning_ttl` · Text · Standard `1h`

Wie lange das Gateway das Reasoning eines Modells vor einem Tool-Aufruf aufbewahrt, für eine OpenAI-Chat-Completions- oder Gemini-App, deren Modell ein anderes Format spricht. Für eine OpenAI-Responses-App, die kein `store: false` sendet, bewahrt es das Reasoning vor einem Tool-Aufruf auf und den Text, wo das Projekt beim Anbieter gespeicherte Antworten erlaubt. Mit dem Hauptschlüssel verschlüsselt und nur an Anfragen mit demselben API-Schlüssel zurückgegeben. `0s` schaltet es ab; sonst 1m bis 24h.

[Formatübersetzung](../concepts/format-translation.md#chat-completions) erklärt, wie das Gateway es aufbewahrt.

### Alias-Routen

#### `KAESO_ROUTES_CLASSIFY_CACHE_TTL`

`routes.classify_cache_ttl` · Text · Standard `1h`

Wie lange eine Anfrage mit demselben Text das Label übernimmt, das ein Entscheidungsmodell dem [Klassifizierungsschritt](../concepts/alias-routes.md#klassifizierung) einer Alias-Route gab, ohne erneut zu fragen, etwa für die Werkzeugaufrufe, die ein Coding-Agent nach einer Nachricht sendet. Valkey hält das Label unter einem Hash des Textes, nie den Text. `0s` fragt jedes Mal; sonst 1m bis 24h.

### Antwort-Cache

#### `KAESO_RESPONSE_CACHE_ENABLED`

`response_cache.enabled` · Bool · Standard `true`

Projekte dürfen den [Antwort-Cache](../console/response-cache.md) einschalten. `false` hält ihn in jedem Projekt aus und speichert nichts.

#### `KAESO_RESPONSE_CACHE_MAX_ENTRY_SIZE`

`response_cache.max_entry_size` · Text · Standard `1MiB`

Größte Antwort, die der Cache behält. Eine größere wird trotzdem geliefert, aber nicht gecacht.

#### `KAESO_RESPONSE_CACHE_MEMORY_SHARE`

`response_cache.memory_share` · Ganzzahl · Standard `50`

Prozent von `maxmemory` in Valkey, ab dem der Cache keine neuen Antworten mehr speichert, damit Zähler der Limits immer Platz haben; 1 bis 90. Wird ignoriert, wenn Valkey kein `maxmemory` setzt.

Gecachte Antworten bleiben in Valkey, bis die Dauer ihres Projekts abläuft. Das mitgelieferte Valkey lehnt Schreibvorgänge ab, wenn es voll ist. Geben Sie ihm also mit `VALKEY_MAXMEMORY` mehr Speicher, bevor Sie den Anteil erhöhen.

### Anfrage- und Antwortkörper

#### `KAESO_BODY_LIMITS_MODEL_API`

`body_limits.model_api` · Text · Standard `32MiB`

Größter Anfragekörper der Modell-API und der Chat-Anfragen des Playground. Er entspricht der 32-MB-Grenze von Anthropic für Anfragen, sodass lange Agent-Unterhaltungen mit Bildern und Dokumenten hineinpassen; senken Sie ihn, um den Speicher pro Anfrage klein zu halten. Ein mit `Content-Encoding: gzip` oder `zstd` gesendeter Body zählt mit seiner entpackten Größe, für diese Grenze ebenso wie für die Bild- und Audiogrenzen.

#### `KAESO_BODY_LIMITS_IMAGES`

`body_limits.images` · Text · Standard `64MiB`

Größter Anfrage-Body der Bild-Endpunkte und der Bildanfragen des Playground, Uploads eingeschlossen. OpenAI nimmt in einer Bearbeitung bis zu 16 Bilder von je 50 MB; erhöhen Sie den Wert für große Uploads und denken Sie an den Speicher jeder Anfrage, denn ein Upload wird gehalten, während er übersetzt wird.

#### `KAESO_BODY_LIMITS_AUDIO`

`body_limits.audio` · Text · Standard `26MiB`

Größter Anfrage-Body der Endpunkte für Transkription und Übersetzung, der Transkriptionen des Playground und jedes Uploads an die Endpunkte von ElevenLabs, etwa Speech to Text und Stimmwechsel, der Upload eingeschlossen. OpenAI nimmt Audiodateien bis 25 MB; erhöhen Sie den Wert für Anbieter mit größeren Dateien, etwa Groqs 100 MB im bezahlten Tarif, und denken Sie daran, dass ein Upload gehalten wird, während er übersetzt wird.

#### `KAESO_BODY_LIMITS_DECISIONS`

`body_limits.decisions` · Text · Standard `64MiB`

Größter Anfrage-Body der Entscheidungs-Endpunkte `/v1/decisions`, `/v1/systemone` und `/v1beta/decisions`, Bilder eingeschlossen. Gemini nimmt bis zu 100 MB eingebettete Medien, TypeSafe 32 MiB; ein Body wird gehalten, während er übersetzt wird.

#### `KAESO_BODY_LIMITS_IN_FLIGHT`

`body_limits.in_flight` · Text · Standard `512MiB`

Speicher, den Modell-API und Playground gleichzeitig zum Übersetzen von Anfragen nutzen dürfen, geschätzt aus jedem Körper, wie er ankommt, und aus seinen Nachrichten, Blöcken und Werkzeugen. Eine Anfrage hält ihre Schätzung, während sie decodiert und codiert wird, danach bis zu ihrem Ende nur, was belegt bleibt: ihre decodierte Anfrage samt Nachrichten, Blöcken, Werkzeugen und Token-IDs, eine zweite Kopie davon, solange der Anbieter noch gebeten werden kann, ihre Eingabe-Token zu zählen, den an den Anbieter gesendeten Körper, bis er antwortet, und, solange Inhalte protokolliert werden, noch einmal die Größe ihres Körpers für ihren Protokolleintrag. Ein Schlüssel hält höchstens ein Viertel, und eine größere Anfrage nimmt das Viertel. Eine Anfrage, die binnen 10 Sekunden keinen Platz findet, erhält 503 mit `Retry-After: 10`, im Anthropic-Format 529. Die Antworten der Anbieter haben noch einmal so viel für sich: Eine ganz gelesene Antwort oder ein Stream, während er eintrifft, belegt das Vierfache seiner Größe, bis die Anfrage endet. Eine Antwort, die innerhalb von 10 Sekunden keinen Platz findet, erhält 503, und ein Stream, der mehr als den ganzen Speicher belegen würde, endet mit einem Fehlerereignis.

#### `KAESO_BODY_LIMITS_PLATFORM_API`

`body_limits.platform_api` · Text · Standard `1MiB`

Größter Anfragekörper der Platform API, Sprach-, Sound-, Musik- und Video-Prompts des Playground eingeschlossen; seine Chats, Bilder und Transkripte nehmen die Grenzen der Modell-API.

#### `KAESO_BODY_LIMITS_PROVIDER_RESPONSE`

`body_limits.provider_response` · Text · Standard `128MiB`

Größter Antwortkörper, den das Gateway ohne Streaming von einem Anbieter liest. Ein größerer lässt die Anfrage mit 502 scheitern.

### Anfrageprotokolle

#### `KAESO_LOGS_BUFFER_SIZE`

`logs.buffer_size` · Text · Standard `256MiB`

Speicher für Zeilen der Anfrageprotokolle, die auf ClickHouse warten, etwa 50.000 Anfragen mit je 2 KB Prompt. Auch Anfragen, die enden, während PostgreSQL nicht erreichbar ist, warten dort, weil die Einstellungen des Projekts sagen, was protokolliert wird. Darüber hinaus fallen die ältesten Zeilen weg: Das Protokoll des Gateways sagt es, höchstens einmal pro Minute, und `kaeso_log_rows_dropped_total` zählt sie.

#### `KAESO_LOGS_FLUSH_INTERVAL`

`logs.flush_interval` · Text · Standard `1s`

Wie oft das Gateway wartende Zeilen nach ClickHouse schreibt.

#### `KAESO_LOGS_FLUSH_ROWS`

`logs.flush_rows` · Ganzzahl · Standard `5000`

Wartende Zeilen schreiben, sobald so viele warten, mindestens 1.

### Nutzungs-Spool

#### `KAESO_USAGE_SPOOL_DIR`

`usage.spool_dir` · Text · Standard `/var/lib/kaeso/spool`

Ordner, in dem das Gateway die Nutzung protokolliert, die es noch nicht nach PostgreSQL geschrieben hat, für das nächste Gateway, das nach seinem Stopp oder Abbruch startet: ein absoluter Pfad oder `off`.

Das Gateway schreibt die gezählte Nutzung alle 10 Sekunden nach PostgreSQL, und jede Sekunde, sobald es stoppt. Bis dahin kommt die Nutzung jeder Anfrage innerhalb von 50 Millisekunden zusätzlich in ein Journal in diesem Ordner, auf die Festplatte synchronisiert, in einem eigenen Ordner des Gateways, den es gesperrt hält, solange es läuft. Am Ende eines Stopps versucht es PostgreSQL bis zu 10 Sekunden lang weiter, neben dem letzten Schreiben der Anfrageprotokolle. Nutzung, die PostgreSQL dann noch nicht angenommen hat, weil es nicht erreichbar ist oder ein Schreibvorgang kollidiert, bleibt im Journal. Ein Gateway, das abgebrochen wird, durch `SIGKILL` oder weil sein Speicher ausgeht, hinterlässt sein Journal ebenfalls und verliert höchstens die Nutzung seiner letzten 50 Millisekunden. Das nächste Gateway, das mit dem Ordner startet, schreibt im Hintergrund, was nicht mehr laufende Gateways dort hinterlassen haben, und entfernt ihre Journale; das Journal eines Gateways, das noch läuft, bleibt seines. PostgreSQL behält die ID jedes Schreibvorgangs von Nutzung 30 Tage lang, sodass Nutzung, die zwei Gateways schreiben oder die ein Gateway kurz vor seinem Stopp geschrieben hat, einmal zählt. Solange PostgreSQL nicht erreichbar ist, wartet die inzwischen gezählte Nutzung als ein Schreibvorgang, sodass das Journal mit der Zahl der genutzten Projekte, Schlüssel und Modelle wächst, nicht mit der Zahl der Anfragen.

| Vorlage | Spool |
| --- | --- |
| Compose-Paket, Coolify, Dokploy, CapRover | Das Volume `kaeso_gateway_spool` (CapRover: `<app>-gateway-spool`), das alle Gateways teilen |
| [Kubernetes](platforms/kubernetes.md#nutzungs-spool) | Ein eigener Ordner des Pods, außer `gateway.usageSpool.existingClaim` nennt einen Claim |
| AWS, Google Cloud, Fly.io, Render, Railway, DigitalOcean | `off`: Dort überdauert keine Festplatte die Instanz. Binden Sie ein Volume ein und richten Sie den Ordner darauf, um ihn einzuschalten |

Ist der Spool aus oder kann das Gateway den Ordner nicht schreiben, geht Nutzung verloren, die PostgreSQL am Ende eines Stopps nicht angenommen hat, und ein abgebrochenes Gateway verliert die Nutzung von bis zu seinen letzten 10 Sekunden. Das Gateway protokolliert, wie viele Zeilen es sind, und zählt sie in `kaeso_usage_rows_dropped_total`, und eines, das den Ordner nicht schreiben kann, meldet das bei jedem Start in seinem Log ([Metriken](monitoring.md#metriken)). Spool-Dateien enthalten Zählungen der Nutzung mit IDs von Projekt, Schlüssel und Mitglied, nie Inhalte von Anfragen.

### Traces

Das Gateway kann von jeder Modellanfrage und jedem MCP-Tool-Aufruf einen Trace an einen OpenTelemetry-Collector senden ([Traces](monitoring.md#traces)).

#### `KAESO_OTEL_ENDPOINT`

`otel.endpoint` · Text

Die OTLP/HTTP-Adresse eines Collectors, etwa `http://otel-collector:4318`. Das Gateway sendet JSON an ihr `/v1/traces` oder an die Adresse selbst, wenn sie auf `/v1/traces` endet, über den Proxy in `HTTPS_PROXY`, wenn einer gesetzt ist. Nicht gesetzt oder leer sendet es keine Traces.

#### `KAESO_OTEL_HEADERS`

`otel.headers` · Text · Secret

Header für den Collector, als durch Kommas getrennte Paare `name=value`, etwa `authorization=Bearer%20<token>`. Ein Wert darf prozentkodiert sein, wie in `OTEL_EXPORTER_OTLP_HEADERS`.

#### `KAESO_OTEL_SERVICE_NAME`

`otel.service_name` · Text · Standard `kaeso-gateway`

Der `service.name` der Traces.

#### `KAESO_OTEL_CONTENT`

`otel.content` · Bool · Standard `false`

Fügt dem Trace den Prompt und die Antwort hinzu, nur bei Anfragen, deren Inhalt das Anfrageprotokoll behält. Bilder, Audio und Dateien werden nie exportiert.

#### `KAESO_OTEL_SAMPLE_RATIO`

`otel.sample_ratio` · Text · Standard `1.0`

Der Anteil der Anfragen ohne `traceparent`, die einen Trace bekommen, von `0` bis `1`. Eine Anfrage mit einem folgt der Wahl der App.

#### `KAESO_OTEL_BUFFER_SIZE`

`otel.buffer_size` · Ganzzahl · Standard `20000`

Spans, die auf den Collector warten, mindestens 1. Darüber hinaus fallen die ältesten weg.

#### `KAESO_OTEL_FLUSH_INTERVAL`

`otel.flush_interval` · Text · Standard `5s`

Wie oft das Gateway wartende Spans sendet, von `100ms` bis `5m`. Ein voller Stapel von 512 geht sofort.

### Standards der Instanz

Diese Einstellungen legen nur die Anfangswerte einer neuen Installation fest. Danach ändern Instanz-Admins sie über die Platform API oder in der Konsole: unter **Einstellungen** › **Instanz** › **Allgemein**, die Aufbewahrung unter **Einstellungen** › **Instanz** › **Protokollierung**. Die gespeicherten Werte haben Vorrang.

#### `KAESO_INSTANCE_ORG_CREATION`

`instance.org_creation` · Text · Standard `instance_admins`

Wer Organisationen anlegen darf: `instance_admins` oder `everyone`.

#### `KAESO_INSTANCE_ACCOUNT_CREATION`

`instance.account_creation` · Text · Standard `invitation_only`

Wer ohne Einladung ein Konto anlegen darf: `invitation_only` oder `everyone`.

#### `KAESO_INSTANCE_METADATA_RETENTION_DAYS`

`instance.metadata_retention_days` · Ganzzahl · Standard `90`

Tage, die neue Organisationen Metadaten der Anfrageprotokolle aufbewahren, mindestens 1 und höchstens das Maximum unten.

#### `KAESO_INSTANCE_CONTENT_RETENTION_DAYS`

`instance.content_retention_days` · Ganzzahl · Standard `30`

Tage, die neue Organisationen Inhalte der Anfrageprotokolle aufbewahren, mindestens 1 und nie länger als die Metadaten.

#### `KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS`

`instance.max_metadata_retention_days` · Ganzzahl · Standard `3650`

Längste Aufbewahrung von Metadaten, die eine Organisation wählen darf, höchstens 36500 Tage.

#### `KAESO_INSTANCE_MAX_CONTENT_RETENTION_DAYS`

`instance.max_content_retention_days` · Ganzzahl · Standard `3650`

Längste Aufbewahrung von Inhalten, die eine Organisation wählen darf, höchstens 36500 Tage.

#### `KAESO_INSTANCE_ORG_DELETION`

`instance.org_deletion` · Bool · Standard `true`

Ob sich Organisationen löschen lassen.

#### `KAESO_INSTANCE_ORG_DELETION_GRACE_DAYS`

`instance.org_deletion_grace_days` · Ganzzahl · Standard `7`

Tage, die eine gelöschte Organisation wiederherstellbar und schreibgeschützt bleibt, bevor sie endgültig entfernt wird, 1 bis 90.

#### `KAESO_INSTANCE_TIMEZONE`

`instance.timezone` · Text · Standard `UTC`

Die IANA-Zeitzone einer neuen Installation, etwa `Europe/Berlin`: Die Konsole zeigt jede Zeit darin, und das Update-Fenster richtet sich danach. Die Einrichtungsseite setzt sie auf die Zeitzone des ersten Benutzers; Instanz-Admins ändern sie später in den Instanzeinstellungen.

In der Konsole können Instanz-Admins das Anlegen von Konten und Organisationen außerdem auf bestimmte E-Mail-Domains beschränken.

### Logging

#### `KAESO_LOG_LEVEL`

`log.level` · Text · Standard `info,sqlx=warn`

Log-Level oder Filter, etwa `info` oder `info,kaeso_server=debug`.

#### `KAESO_LOG_FORMAT`

`log.format` · Text · Standard `json`

`json` für strukturierte Logs, `text` für die Entwicklung.

## Anbietereinstellungen

Jeder Anbieter hat eigene Einstellungen, benannt nach seiner ID: den TOML-Schlüssel `providers.<id>.<field>` und die Variable `KAESO_PROVIDERS_<ID>_<FIELD>`, mit der ID in Großbuchstaben und jedem `-` als `_`. Jeder Anbieter, den Kaeso aufruft, hat ein Feld, `base_url` ([Aufrufe an Anbieter](#aufrufe-an-anbieter)). Eine Basis-URL ändert, wohin Anfragen gehen, nicht den Katalog: Modelle und Preise bleiben die von KPMR für die Standardregion des Anbieters. Kosten und Budgets eines Anbieters, der auf eine andere Region zeigt, etwa die China-Region von QwenCloud (`alibaba-cn` in KPMR) oder den US-Endpunkt von xAI, der 10 % mehr kostet, nutzen daher die Preise der Standardregion. Setzen Sie die Preise dieser Region als [Overrides](../console/models-and-aliases.md#werte-eines-modells-ändern) der Modelle, die Sie nutzen. Bei Gemini Enterprise Agent Platform ruft die Voreinstellung den Standort jedes Dienstkonto-Schlüssels an dessen eigenem Host auf; jede andere Basis-URL, etwa ein Private-Service-Connect-Endpunkt, bedient jeden Standort so, wie sie ist. Bei Amazon Bedrock ruft die Voreinstellung die Region jedes Schlüssels an deren eigenem Runtime-Host auf; jede andere Basis-URL, etwa ein VPC-Endpunkt, bedient jede Region so, wie sie ist.

Eine Anbieter-ID besteht aus Kleinbuchstaben und Ziffern mit einzelnen Bindestrichen dazwischen. Eine Anbieter-Variable oder -Tabelle mit einer anderen ID, oder mit der ID eines Anbieters, den Kaeso nicht aufruft, hält das Gateway beim Start an. Die Meldung nennt sie und listet die Anbieter auf.

## Drosselung von API-Schlüsseln

Das Gateway zählt fehlgeschlagene Abfragen von API-Schlüsseln und Access-Tokens von Agenten je Client-Adresse in Valkey, über beide APIs und den [MCP-Server](../api/mcp.md), damit ein Client, der Schlüssel errät, PostgreSQL nicht beschäftigt hält. Nach `KAESO_KEY_FAILURES_PER_ADDRESS` Fehlschlägen innerhalb von `KAESO_KEY_FAILURES_WINDOW` ist die Adresse bis zum Ende des Zeitfensters gesperrt. Jeder Schlüssel von dort, der nicht im Speicher liegt, und jedes Access-Token erhalten dann 429 mit `Retry-After`, im Format der jeweiligen API. Ein [Identitätsanbieter-Token](../coding-agents/open-webui.md) zählt nur, wenn kein Schlüssel des Anbieters es signiert hat: Open WebUI sendet die Tokens aller Mitglieder von einer Adresse, deshalb sperrt ein abgelaufenes Token oder ein Mitglied ohne Zugriff nie die anderen.

- Es zählen nur wohlgeformte Schlüssel, die zu keinem Schlüssel passen. Ein fehlerhafter Wert, ein deaktivierter oder abgelaufener Schlüssel und ein unbekannter Schlüssel, der binnen 30 Sekunden wiederkommt, zählen nicht.
- Gültige Schlüssel zählen nie. Ein Schlüssel, den die Instanz in den letzten 30 Sekunden verwendet hat, funktioniert auch von einer gesperrten Adresse; andere gültige Schlüssel warten das Zeitfenster ab.
- IPv6-Adressen zählen je /64.
- Hinter einem Proxy kommt die Client-Adresse nur dann aus `X-Forwarded-For`, wenn der Proxy in `KAESO_TRUSTED_PROXIES` steht. Sonst teilen sich alle Clients das Kontingent des Proxys.
- Docker Desktop, Colima und rootless Docker leiten veröffentlichte Ports über einen eigenen Proxy weiter. Caddy sieht dann jeden Client unter einer Adresse, und alle Clients teilen sich ein Kontingent. Damit das Limit je Client gilt, betreiben Sie Kaeso auf Docker Engine mit Root-Netzwerk.
- Solange Valkey nicht erreichbar ist, werden Fehlschläge nicht gezählt.

Jede Sperre erhöht `kaeso_key_failure_blocks_total` und protokolliert `too many failed API key lookups from one address` mit der Adresse ([Zustand und Metriken](monitoring.md)).
