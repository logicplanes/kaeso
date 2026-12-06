---
title: Konfiguration
description: Jede Einstellung einer Kaeso-Installation, wohin sie gehört und wie das Gateway sie liest.
order: 6
---

Eine Installation hält ihre Einstellungen neben der `compose.yaml`. Die Variablen aus [der ersten Tabelle](#einstellungen-in-der-env) gehören in die `.env`, jede andere Einstellung des Gateways in die `compose.override.yaml`:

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
| `KAESO_SMTP_HOST`, `KAESO_SMTP_PORT`, `KAESO_SMTP_TLS`, `KAESO_SMTP_USER`, `KAESO_SMTP_PASSWORD`, `KAESO_SMTP_FROM` | `KAESO_SMTP_HOST`, sofern E-Mails nicht nur protokolliert werden | Wie das Gateway E-Mails sendet ([E-Mail](#e-mail)). |
| `KAESO_MAIL_TRANSPORT` | nein | `log`, um E-Mails nur zu protokollieren statt sie zu senden. |
| `KAESO_UPDATER_TOKEN`, `COMPOSE_PROFILES` | nein | Das Token, das Gateway und Updater teilen, und `updater`, um den Updater zu starten ([Der Updater](upgrades.md#der-updater)). |
| `KAESO_DIR` | mit dem Updater | Der Ordner der Installation, der einzige, aus dem der Docker-Proxy des Updaters Bind-Mounts erlaubt. |
| `DOCKER_SOCKET` | nein | Der Pfad des Docker-Sockets für den Updater, wenn er nicht `/var/run/docker.sock` ist. |
| `KAESO_SEARCH_ENGINES` | nein | `true`, damit Suchmaschinen und KI-Crawler die Anmeldeseite indexieren dürfen; `false`, der Standard, hält die ganze Installation von ihnen fern. Compose gibt sie an das Gateway und die Konsole weiter ([Suchmaschinen](#suchmaschinen)). |
| `KAESO_TRUSTED_PROXIES` | nein | Die Netze von Proxys, deren `X-Forwarded-For` das Gateway vertraut, standardmäßig `127.0.0.0/8,::1/128` und `EDGE_SUBNET`. Setzen Sie es auf die Adresse Ihres eigenen Proxys ([eigener Reverse Proxy](domains-and-tls.md#eigenen-reverse-proxy-verwenden)). |
| `EDGE_SUBNET` | nein | Das Subnetz des Netzwerks `edge`, standardmäßig `172.30.83.0/24`, dessen `X-Forwarded-For` das Gateway glaubt. Ändern Sie es, wenn der Server diesen Bereich schon nutzt. |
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

Speicher nimmt die Einheiten von Docker, etwa `768m` oder `3g`. Docker beendet einen Dienst, der seine Speichergrenze erreicht, und startet ihn neu. ClickHouse richtet seinen Speicherverbrauch selbst an der Grenze aus. PostgreSQL gibt ein Viertel seiner Grenze den Shared Buffers und plant mit drei Vierteln als Cache.

Valkey hält seine Daten innerhalb von `VALKEY_MAXMEMORY`, standardmäßig `512mb`, was unter `VALKEY_MEMORY` bleibt, damit Valkey nie wegen Speicher beendet wird. Es verdrängt nie einen Schlüssel, um Platz zu schaffen, sodass kein Raten- oder Budgetzähler unbemerkt verschwindet.

Ist Valkey voll, lehnt es neue Schlüssel ab. Bis wieder Platz ist, liest das Gateway aus PostgreSQL statt aus seinem Cache. Es lässt Anfragen unter Ratenlimits und weichen Budgets durch und antwortet unter harten Budgets mit `503`. Den meisten Speicher von Valkey belegt die [Kontinuität des Reasonings](#kontinuität-des-reasonings), die `continuity.reasoning_ttl` begrenzt.

Docker rotiert das Log jedes Dienstes bei 10 MB und behält fünf Dateien.

## Wie das Gateway Einstellungen liest

- **Umgebungsvariablen.** Jede Einstellung hat eine, etwa `KAESO_LOG_LEVEL`. Eine leere Variable gilt als nicht gesetzt.
- **Eine TOML-Datei.** `KAESO_CONFIG=/etc/kaeso/kaeso.toml` liest Einstellungen aus einer Datei, mit den TOML-Schlüsseln unten; eine leere `KAESO_CONFIG` liest keine. Eine Umgebungsvariable hat Vorrang vor der Datei, und ein Schlüssel, der keine Einstellung ist, ist ein Fehler. [`kaeso.example.toml`](https://github.com/logicplanes/kaeso/releases/latest/download/kaeso.example.toml) setzt jede Einstellung außer den Secrets.
- **Secrets aus Dateien.** Jedes Secret kann stattdessen aus der Datei kommen, die `<VARIABLE>_FILE` nennt, etwa `KAESO_MASTER_KEYS_FILE=/run/secrets/master_keys`. Ein abschließender Zeilenumbruch wird ignoriert, und beides zugleich zu setzen ist ein Fehler.
- **Beim Start geprüft.** Fehlt eine Einstellung oder ist sie ungültig, startet das Gateway nicht. Seine Meldung nennt die Einstellung und gibt nie ein Secret aus. `kaeso-gateway config check` führt dieselben Prüfungen aus, ohne es zu starten ([Das Gateway startet immer wieder neu](troubleshooting.md#das-gateway-startet-immer-wieder-neu)). Eine `KAESO_`-Variable, die keine Einstellung benennt, wird mit einer Warnung im Log ignoriert.

| Typ | Werte |
| --- | --- |
| Text | Text, URLs, Adressen (`0.0.0.0:8080`), Dauern aus ganzen Zahlen mit Einheit (`250ms`, `10s`, `5m`, `24h`, `2d` oder kombiniert `1h 30m`), Größen (`32MiB`, `1MB` oder eine Anzahl Bytes) und die aufgeführten Auswahlwerte |
| Bool | `true` oder `false`; auch `1` und `0`, `yes` und `no`, `on` und `off` |
| Ganzzahl | Eine ganze Zahl, null oder größer |

## Einstellungen

### Adressen

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_LISTEN`<br>`listen` | Text | `0.0.0.0:8080` | Adresse der Modell-API, der Platform API und der Health-Checks. |
| `KAESO_METRICS_LISTEN`<br>`metrics_listen` | Text | `127.0.0.1:9100` | Adresse der Prometheus-Metriken. Nie öffentlich weiterleiten. Das Gateway-Image setzt `0.0.0.0:9100`, damit ein aus dem Container veröffentlichter Port sie erreicht; [Zustand und Metriken](monitoring.md#metriken) zeigt, wie. |
| `KAESO_PUBLIC_URL`<br>`public_url` | Text | erforderlich | Die Adresse, die Personen und Apps verwenden, etwa `https://kaeso.example.com`, ohne Pfad. Sie muss `https` sein, außer `http` auf einer Loopback-Adresse für die Entwicklung. |
| `KAESO_TRUSTED_PROXIES`<br>`trusted_proxies` | Text | `127.0.0.0/8,::1/128` | Kommagetrennte Netze von Proxys, deren `X-Forwarded-For` das Gateway vertraut. `trusted_proxies = ""` in der TOML-Datei vertraut keinem; eine leere Variable behält den Standard. |
| `KAESO_SHUTDOWN_GRACE`<br>`shutdown_grace` | Text | `30s` | Wie lange laufende Anfragen und Streams nach dem Signal zum Beenden noch laufen dürfen. Was dann noch offen ist, endet mit 503 und wird abgerechnet und protokolliert. Compose gibt dem Gateway 75 Sekunden zum Beenden; wenn Sie diesen Wert erhöhen, erhöhen Sie `stop_grace_period` des Dienstes `gateway` in `compose.override.yaml` um ebenso viel. |
| `KAESO_SERVER_HEADER_READ_TIMEOUT`<br>`server.header_read_timeout` | Text | `30s` | Wie lange ein Client für die Header einer Anfrage brauchen oder eine Verbindung zwischen Anfragen ruhen lassen darf; 1s bis 10m. Eine laufende Antwort bricht es nie ab. |
| `KAESO_SERVER_BODY_READ_TIMEOUT`<br>`server.body_read_timeout` | Text | `30s` | Wie lange das Gateway auf den nächsten Teil eines Anfrage-Bodys wartet, bevor es die Anfrage mit 400 ablehnt; 1s bis 10m. |
| `KAESO_SERVER_BODY_READ_DEADLINE`<br>`server.body_read_deadline` | Text | `60s` | Wie lange das Gateway auf einen ganzen Anfrage-Body wartet, wie gleichmäßig seine Teile auch ankommen, bevor es die Anfrage mit 400 ablehnt; 1s bis 1h. Ein Body von 32 MiB, die Standardgrenze der Modell-API, kommt bei 4,5 Mbit/s rechtzeitig an; erhöhen Sie den Wert für Apps mit langsameren Verbindungen. |
| `KAESO_SERVER_MAX_CONNECTIONS`<br>`server.max_connections` | Ganzzahl | `4096` | Verbindungen, die das Gateway gleichzeitig bedient, von Apps oder einem vorgeschalteten Proxy. Weitere warten in der Warteschlange des Betriebssystems, bis eine schließt. Der Standard entspricht der Standard-Warteschlange von Linux, `net.core.somaxconn`. Jeder offene Stream hält zusätzlich eine Verbindung zu seinem Anbieter, daher hebt das Gateway beim Start seine Grenze für offene Dateien so weit an, wie das System erlaubt, und warnt, wenn sie unter dem Doppelten dieser Zahl plus 256 bleibt. `kaeso_connections_open` im Vergleich zu `kaeso_connections_max` zeigt, wie nah ein Gateway daran ist ([Metriken](monitoring.md#metriken)). |

Auf einer Loopback-Adresse mit `http`, etwa `http://localhost:8080`, kommt das Sitzungscookie ohne `Secure` und ohne das Präfix `__Host-` aus, sodass die Konsole auf Ihrem Rechner über einfaches HTTP funktioniert.

### Browser-Apps

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_CORS_ALLOWED_ORIGINS`<br>`cors.allowed_origins` | Text | — | Kommagetrennte Origins von Web-Apps, die die Modell-API aus dem Browser aufrufen dürfen, etwa `https://app.example.com,http://localhost:5173`. Nur diese erhalten CORS-Header, nur unter `/v1`, `/v1beta` und `/v2`, und mit `*` startet das Gateway nicht. |
| `KAESO_CORS_ALLOWED_HEADERS`<br>`cors.allowed_headers` | Text | nicht gesetzt | Kommagetrennte Header-Namen, die Browser-Apps auf diesen Origins zusätzlich zu denen der SDKs senden dürfen, etwa `x-plan` für eine [Alias-Route](../concepts/alias-routes.md), die danach leitet. Namen werden kleingeschrieben; `*`, ein Name, der kein Header-Name ist, `cookie`, `forwarded` und `x-forwarded-…` stoppen das Gateway beim Start. |

Ohne diese Einstellung sendet Kaeso keine CORS-Header. Die [Modell-API](../api/model-api.md) erklärt, wie eine Browser-App Kaeso aufruft.

### Datenbanken

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_POSTGRES_URL`<br>`postgres.url` | Text, Secret | erforderlich | Verbindungs-URL für PostgreSQL. |
| `KAESO_POSTGRES_POOL_SIZE`<br>`postgres.pool_size` | Ganzzahl | `20` | Größe des PostgreSQL-Verbindungspools jeder Gateway-Instanz, mindestens 1. Hintergrundjobs öffnen außerhalb davon bis zu 11 eigene Verbindungen, solange sie laufen, und jede Release-Prüfung, die ein Instanz-Admin startet, eine weitere. `max_connections` von PostgreSQL muss beides für jede Instanz abdecken. |
| `KAESO_POSTGRES_TCP_KEEPALIVE`<br>`postgres.tcp_keepalive` | Text | `0` | Wie lange eine PostgreSQL-Verbindung still sein darf, bevor das Gateway TCP-Keepalive-Proben sendet, danach eine in jedem solchen Abstand; 1s bis 1h oder `0` für keine. Für PostgreSQL mit Failover passt `10s` ([mehrere Gateways](scaling.md#bei-einem-postgresql-failover)). |
| `KAESO_POSTGRES_TCP_USER_TIMEOUT`<br>`postgres.tcp_user_timeout` | Text | `0` | Wie lange Daten oder Keepalive-Proben, die das Gateway an PostgreSQL gesendet hat, unbeantwortet bleiben dürfen, bevor es die Verbindung schließt; 1s bis 1h oder `0` für die Grenze des Systems, etwa 15 Minuten. Eine lange Anweisung auf einem Server, der antwortet, bricht es nie ab; für PostgreSQL mit Failover passen `30s`. |
| `KAESO_CLICKHOUSE_URL`<br>`clickhouse.url` | Text, Secret | — | HTTP-URL für ClickHouse mit Benutzer und Passwort, etwa `http://kaeso:secret@clickhouse:8123`. Nicht gesetzt oder leer schaltet die Anfrageprotokolle aus. |
| `KAESO_CLICKHOUSE_DATABASE`<br>`clickhouse.database` | Text | `kaeso` | ClickHouse-Datenbank für die Anfrageprotokolle, aus Buchstaben, Ziffern und `_`. Das Gateway legt sie an, wenn sie fehlt. |
| `KAESO_CLICKHOUSE_READ_TIMEOUT`<br>`clickhouse.read_timeout` | Text | `120s` | Wie lange ein Lesen der Anfrageprotokolle oder ihrer Auswertungen auf ClickHouse wartet, bevor es scheitert; 1s bis 1h. Ein ClickHouse, das nicht mehr antwortet, hält dann keine Anfrage der Konsole dauerhaft fest. Erhöhen Sie den Wert, wenn lange Auswertungszeiträume auf einer großen Installation mehr Zeit brauchen. |
| `KAESO_VALKEY_URL`<br>`valkey.url` | Text, Secret | erforderlich | URL für Valkey (oder Redis) mit dem Passwort, etwa `redis://:secret@valkey:6379`. |
| `KAESO_VALKEY_KEY_PREFIX`<br>`valkey.key_prefix` | Text | `kaeso:` | Präfix aller Valkey-Schlüssel und -Kanäle, um eine Valkey-Instanz zwischen Installationen zu teilen, die einander vertrauen. |
| `KAESO_VALKEY_CA`<br>`valkey.ca` | Text | nicht gesetzt | PEM der Stelle, die das Zertifikat des Valkey-Servers signiert hat, für eine `rediss://`-URL mit privater Stelle, wie sie eine verwaltete Datenbank oft hat. |

Das Gateway prüft eine PostgreSQL-Verbindung aus dem Pool vor jeder Nutzung, höchstens 2 Sekunden lang. Eine, die nicht antwortet, wie nach einem Failover, der die Verbindungen des alten Servers hängen ließ, schließt es zusammen mit jeder Verbindung, die vor ihr geöffnet wurde, und die Anfrage bekommt eine neue Verbindung: Sie wartet diese 2 Sekunden einmal, statt zu scheitern. Verbindungen werden nach 30 Minuten ersetzt, sodass ein Gateway die neue Adresse eines Servers erreicht, und nach 5 Minuten ohne Nutzung. Bricht die Verbindung ab, während eine Anfrage liest, wer angemeldet ist oder was er in einer Organisation darf, liest das Gateway noch einmal auf einer anderen Verbindung; einen Schreibvorgang sendet es nie zweimal, da PostgreSQL ihn ausgeführt haben kann, bevor die Antwort verloren ging.

Nach einem Failover kann der alte Primary als Standby zurückkommen, der antwortet, aber keine Schreibvorgänge annimmt. Das Gateway behält keine neue Verbindung zu einem Server, dessen `transaction_read_only` `on` ist: Eine Anfrage wartet bis zu 5 Sekunden auf einen, der Schreibvorgänge annimmt, und bekommt dann eine 503. Der erste Schreibvorgang, den PostgreSQL als schreibgeschützt ablehnt, bekommt ebenfalls eine 503. Sobald ein Schreibvorgang abgelehnt wird oder eine neue Verbindung den Server schreibgeschützt vorfindet, ersetzt das Gateway jede zuvor geöffnete Verbindung, sodass die nächsten Schreibvorgänge den neuen Primary erreichen, sobald seine Adresse es tut.

Verschwindet der Host oder das Netz eines Servers, während eine Anweisung läuft, kommt nichts mehr, nicht einmal ein Fehler, und standardmäßig wartet die Anweisung dauerhaft. Sind `KAESO_POSTGRES_TCP_KEEPALIVE` und `KAESO_POSTGRES_TCP_USER_TIMEOUT` gesetzt, etwa auf `10s` und `30s`, beendet TCP diese Verbindung nach dem User-Timeout, und die Anfrage bekommt eine 503. Schalten Sie beide ein, wo PostgreSQL auf einen anderen Host umschaltet. Standardmäßig sind sie aus, weil sie jede Anweisung etwas kosten. Das Gateway öffnet dann jede PostgreSQL-Verbindung selbst und reicht sie über einen Socket im Speicher an seine Datenbankbibliothek weiter. Mit PostgreSQL auf demselben Host waren das gemessen etwa 75 bis 160 Mikrosekunden mehr je Roundtrip und unter Last die Hälfte der Anweisungen pro Sekunde. Eine Modellanfrage erreicht PostgreSQL selten, daher tragen vor allem die Konsole und die Hintergrundjobs diese Kosten. Hinter PgBouncer oder einem anderen Proxy sehen die Timeouts nur den Proxy und beenden eine Verbindung deshalb nur, wenn der Proxy selbst verschwindet. Beide gelten unter Linux, wo Kaesos Images laufen; ein für macOS oder Windows gebautes Gateway ignoriert sie.

### Hauptschlüssel

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_MASTER_KEYS`<br>`master_keys` | Text, Secret | erforderlich | Hauptschlüssel als `id:base64,…`, der aktive zuerst. `kaeso-gateway master-key generate` erzeugt einen ([Backups und Hauptschlüssel](backups.md)). |
| `KAESO_SETUP_EMAIL`<br>`setup.email` | Text | nicht gesetzt | Solange kein Benutzer existiert, sendet jeder Start des Gateways den einmaligen Einrichtungslink an diese Adresse, für Installationen ohne Shell für `kaeso-gateway setup-link`. Jeder gesendete Link gilt, bis die Einrichtung erledigt ist oder `kaeso-gateway setup-link` einen neuen ausgibt, auch wenn mehrere Gateways zugleich starten; braucht `mail.transport` `smtp` ([der erste Start](how-it-works.md#der-erste-start)). |

### E-Mail

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_SMTP_HOST`<br>`smtp.host` | Text | — | SMTP-Server. Erforderlich, außer `mail.transport` ist `log`. |
| `KAESO_SMTP_PORT`<br>`smtp.port` | Ganzzahl | `587` | SMTP-Port. |
| `KAESO_SMTP_TLS`<br>`smtp.tls` | Text | `starttls` | `starttls`, `tls` für implizites TLS (meist Port 465) oder `none` nur für einen lokalen Mail-Catcher. |
| `KAESO_SMTP_USER`<br>`smtp.user` | Text | — | SMTP-Benutzername, falls der Server einen braucht. Benutzer und Passwort gehören zusammen: Eines allein hält das Gateway beim Start an. |
| `KAESO_SMTP_PASSWORD`<br>`smtp.password` | Text, Secret | — | SMTP-Passwort. |
| `KAESO_SMTP_FROM`<br>`smtp.from` | Text | `Kaeso <kaeso@localhost>` | Absender jeder E-Mail. `compose.yaml` setzt `Kaeso <kaeso@` und Ihre Domain. |
| `KAESO_MAIL_TRANSPORT`<br>`mail.transport` | Text | `smtp` | `smtp` oder `log`, um nur die Art jeder E-Mail zu protokollieren, nie Empfänger oder Inhalt. |

### Anmeldung

Diese Einstellungen schalten Passwörter und Anmeldelinks für die ganze Installation ein oder aus. Die Konsole zeigt sie an, und eine hier abgeschaltete Methode lässt sich dort nicht einschalten. Für Single Sign-on gibt es keine Einstellung der Installation: Es funktioniert für eine Organisation, sobald ihr Admin einen Identitätsanbieter verbindet ([Anmeldung und Single Sign-on](sign-in.md)).

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_AUTH_PASSWORD`<br>`auth.password` | Bool | `true` | Anmeldung mit E-Mail und Passwort erlauben. |
| `KAESO_AUTH_MAGIC_LINK`<br>`auth.magic_link` | Bool | `true` | Anmeldung mit einem Link per E-Mail erlauben. |
| `KAESO_AUTH_DEMO_USER`<br>`auth.demo_user` | Text | — | Macht die Installation zu einer öffentlichen, schreibgeschützten Demo: die E-Mail-Adresse eines bestehenden Benutzers, als der jeder Besucher angemeldet wird. Jeder Besucher sieht nur seine eigene Sitzung, nichts lässt sich ändern, und die Modell-API und MCP sind aus ([eine öffentliche Demo betreiben](installation.md#eine-öffentliche-demo-betreiben)). |
| `KAESO_AUTH_OIDC_ALLOW_PRIVATE_NETWORKS`<br>`auth.oidc_allow_private_networks` | Bool | `false` | OIDC-Anfragen und das Lesen von SAML-Metadaten an private und Loopback-Adressen erlauben, für einen Identitätsanbieter in Ihrem eigenen Netz. Schalten Sie es nur ein, wo Admins von Organisationen Ihr internes Netz über das Gateway erreichen dürfen. Link-lokale Adressen und Metadaten-Adressen von Clouds wie `169.254.169.254` bleiben gesperrt. |

### Rechtliche Seiten

Setzen Sie diese Einstellungen, wenn Ihre Installation öffentlich ist und das Recht am Ort des Betriebs ein Impressum oder eine Datenschutzerklärung verlangt. Die Konsole verlinkt jede gesetzte Seite auf ihren Anmeldeseiten und im Menü am Fuß der Seitenleiste, in einem neuen Tab. Ohne sie verlinkt sie keine.

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_LEGAL_IMPRINT_URL`<br>`legal.imprint_url` | Text | — | Die `https`-Adresse Ihres Impressums, etwa `https://example.com/imprint`. |
| `KAESO_LEGAL_PRIVACY_URL`<br>`legal.privacy_url` | Text | — | Die `https`-Adresse Ihrer Datenschutzerklärung, etwa `https://example.com/privacy`. |

### Suchmaschinen

Der Server der Konsole liest diese Einstellung ebenfalls, aus seiner Umgebung. Setzen Sie `KAESO_SEARCH_ENGINES` deshalb für Gateway und Konsole gleichermaßen, nie nur den TOML-Schlüssel, der allein das Gateway erreicht. `compose.yaml` gibt die Variable aus `.env` an beide weiter, das Helm-Chart nimmt `searchEngines`, und jede Plattform-Vorlage setzt sie an einer Stelle ([verwaltete Plattformen](platforms/index.md#was-jeder-weg-beibehält)). [Suchmaschinen](domains-and-tls.md#suchmaschinen) zeigt, was Crawler in beiden Fällen bekommen.

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_SEARCH_ENGINES`<br>`search_engines` | Bool | `false` | Suchmaschinen und KI-Crawler die Anmeldeseite der Konsole indexieren lassen, und nichts sonst. Aus bitten `robots.txt` und ein `X-Robots-Tag` auf jeder Antwort sie, die ganze Installation draußen zu lassen. Alles außer einem Bool hält Gateway und Konsole beim Start an. |

### Fehlgeschlagene Schlüsselprüfungen

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_KEY_FAILURES_PER_ADDRESS`<br>`key_failures.per_address` | Ganzzahl | `100` | Erlaubte fehlgeschlagene Abfragen von API-Schlüsseln und Access-Tokens von Agenten je Client-Adresse und Zeitfenster, über beide APIs und den MCP-Server zusammen. `0` schaltet die Drosselung ab ([Drosselung von API-Schlüsseln](#drosselung-von-api-schlüsseln)). |
| `KAESO_KEY_FAILURES_WINDOW`<br>`key_failures.window` | Text | `1m` | Das Zeitfenster von `key_failures.per_address`, 1s bis 1h. Eine gesperrte Adresse wartet höchstens so lange. |

### KPMR

Das Gateway hält seine Modelldaten über [KPMR](../kpmr/index.md) aktuell, die Kaeso Provider & Model Registry.

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_KPMR_SYNC`<br>`kpmr.sync` | Bool | `true` | Die Modelldaten von KPMR abrufen, der Kaeso Provider & Model Registry. Aus für Installationen ohne Internet; dann gilt der eingebaute Snapshot. |
| `KAESO_KPMR_URL`<br>`kpmr.url` | Text | `https://kpmr.kaeso.app/v1/catalogue` | Woher der KPMR-Katalog kommt, von KPMR oder einem Spiegel: `https`, oder `http` auf localhost; Weiterleitungen müssen auf seinem Host und bei `https` bleiben, höchstens 3. |
| `KAESO_KPMR_INTERVAL`<br>`kpmr.interval` | Text | `auto` | Wie oft KPMR nach Änderungen gefragt wird: `auto` folgt `refresh_seconds` des Katalogs innerhalb von 5 Minuten bis 24 Stunden, oder eine Dauer von mindestens 5 Minuten wie `6h`. Eine kürzere hält das Gateway beim Start an. |
| `KAESO_KPMR_PUBLIC_KEYS`<br>`kpmr.public_keys` | Text | — | Kommagetrennte Schlüssel, denen das Gateway neben den eingebauten Schlüsseln von KPMR vertraut, je `<key id>:<base64 Ed25519 public key>` oder `<key id>:ml-dsa-87:<base64 ML-DSA-87 public key>`; ein Katalog braucht eine gültige Signatur jedes Algorithmus, der unter seiner Schlüssel-ID steht, der ML-DSA-87-Schlüssel von KPMR als `kpmr-2026-10:ml-dsa-87:…` macht diese Signatur also zur Pflicht. |

### Wechselkurse

Das Gateway holt die Referenzkurse der Europäischen Zentralbank für [Währungen](../concepts/currencies.md) neben dem US-Dollar. Instanz-Admins schalten den Abruf in der Konsole aus.

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_EXCHANGE_RATES_URL`<br>`exchange_rates.url` | Text | `https://www.ecb.europa.eu/stats/eurofxref/` | Der Ordner, aus dem die Euro-Referenzkurse der EZB kommen, der der EZB oder ein Spiegel mit `eurofxref-daily.xml` und `eurofxref-hist-90d.xml`: `https`, oder `http` auf localhost, mit `/` am Ende. |

### Updates

`updates.channel` legt nur den Anfangswert einer neuen Installation fest. Danach ändern Instanz-Admins ihn unter **Instanz** › **Updates**, wo sie auch das Update-Fenster festlegen ([Upgrades](upgrades.md)). `updates.check` gilt bei jeder Prüfung. Mit dem Updater und eingeschaltetem `updates.check` installieren sich neue Releases immer im Update-Fenster selbst; ist es aus, fragt das Gateway keinen Release-Server und installiert nichts von selbst. Das Gateway überspringt `updates.mode` und `KAESO_UPDATES_MODE`, die frühere Releases lasen, und schreibt eine Warnung ins Log, sie zu entfernen.

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_UPDATES_CHECK`<br>`updates.check` | Bool | `true` | Alle 5 Minuten nach neuen Kaeso-Releases suchen. |
| `KAESO_UPDATES_CHANNEL`<br>`updates.channel` | Text | `stable` | Die angebotenen Releases: `stable` oder `prerelease`, um auch Vorabversionen zu erhalten. |
| `KAESO_UPDATES_RELEASES_URL`<br>`updates.releases_url` | Text | `https://update.kaeso.app/v1/releases.json` | Woher die Liste der Releases kommt: update.kaeso.app oder ein Spiegel, der wie die Releases-API von GitHub antwortet. |
| `KAESO_UPDATES_INSTALLED_WITH`<br>`updates.installed_with` | Text | `compose` | Wie Kaeso installiert wurde: `compose`, mit dem Installer oder Docker Compose, oder `helm`, das das [Helm-Chart](platforms/kubernetes.md) setzt. Die Seite **Updates** der Konsole zeigt die passenden Befehle. |
| `KAESO_USAGE_REPORT`<br>`usage_report` | Bool | — | Der anonyme [Nutzungsbericht](usage-report.md), einmal am Tag nach einer Release-Suche. Nicht gesetzt, wird nichts gesendet, bis ein Instanz-Admin in der Konsole zustimmt; `on` sendet ihn ohne zu fragen, für Installationen, bei denen sich niemand anmeldet; `off` sendet ihn nie und fragt nicht. Mit `updates.check` aus wird er auch nicht gesendet. |
| `KAESO_FEEDBACK`<br>`feedback` | Bool | `true` | **Feedback senden** im Kontomenü der Konsole anbieten; das Gateway leitet jede Nachricht signiert an den Release-Server weiter ([Feedback aus der Konsole](feedback.md)). Aus blendet es aus, ebenso `updates.check` aus. Instanz-Admins schalten es auch in der Konsole aus. |
| `KAESO_UPDATER_URL`<br>`updater.url` | Text | `http://updater:8081` | Adresse des Updaters. |
| `KAESO_UPDATER_TOKEN`<br>`updater.token` | Text, Secret | — | Das Token, das Gateway und Updater teilen, mindestens 32 Zeichen. Ohne es ruft das Gateway den Updater nie auf. |

### Aufrufe an Anbieter

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_PROVIDERS_OPENAI_BASE_URL`<br>`providers.openai.base_url` | Text | `https://api.openai.com` | Basis-URL der OpenAI-API. |
| `KAESO_PROVIDERS_ANTHROPIC_BASE_URL`<br>`providers.anthropic.base_url` | Text | `https://api.anthropic.com` | Basis-URL der Anthropic-API. |
| `KAESO_PROVIDERS_DEEPSEEK_BASE_URL`<br>`providers.deepseek.base_url` | Text | `https://api.deepseek.com` | Basis-URL der DeepSeek-API. |
| `KAESO_PROVIDERS_XAI_BASE_URL`<br>`providers.xai.base_url` | Text | `https://api.x.ai` | Basis-URL der SpaceX-API. |
| `KAESO_PROVIDERS_TOGETHERAI_BASE_URL`<br>`providers.togetherai.base_url` | Text | `https://api.together.ai` | Basis-URL der Together-AI-API. |
| `KAESO_PROVIDERS_GROQ_BASE_URL`<br>`providers.groq.base_url` | Text | `https://api.groq.com/openai` | Basis-URL der API von Groq. |
| `KAESO_PROVIDERS_OPENROUTER_BASE_URL`<br>`providers.openrouter.base_url` | Text | `https://openrouter.ai/api` | Basis-URL der API von OpenRouter. |
| `KAESO_PROVIDERS_MISTRAL_BASE_URL`<br>`providers.mistral.base_url` | Text | `https://api.mistral.ai` | Basis-URL der Mistral-API. |
| `KAESO_PROVIDERS_VERCEL_BASE_URL`<br>`providers.vercel.base_url` | Text | `https://ai-gateway.vercel.sh` | Basis-URL der Vercel-API. |
| `KAESO_PROVIDERS_COHERE_BASE_URL`<br>`providers.cohere.base_url` | Text | `https://api.cohere.ai/compatibility` | Basis-URL der Cohere-API. |
| `KAESO_PROVIDERS_OLLAMA_CLOUD_BASE_URL`<br>`providers.ollama-cloud.base_url` | Text | `https://ollama.com` | Basis-URL der Ollama-Cloud-API. |
| `KAESO_PROVIDERS_MOONSHOTAI_BASE_URL`<br>`providers.moonshotai.base_url` | Text | `https://api.moonshot.ai` | Basis-URL der Moonshot-AI-API. |
| `KAESO_PROVIDERS_ALIBABA_BASE_URL`<br>`providers.alibaba.base_url` | Text | `https://ap-southeast-1.maas.qwencloudapi.com/compatible-mode` | Basis-URL der QwenCloud-API. |
| `KAESO_PROVIDERS_CEREBRAS_BASE_URL`<br>`providers.cerebras.base_url` | Text | `https://api.cerebras.ai` | Basis-URL der Cerebras-API. |
| `KAESO_PROVIDERS_ZAI_BASE_URL`<br>`providers.zai.base_url` | Text | `https://api.z.ai/api/anthropic` | Basis-URL der Z.ai-API. |
| `KAESO_PROVIDERS_MINIMAX_BASE_URL`<br>`providers.minimax.base_url` | Text | `https://api.minimax.io/anthropic` | Basis-URL der MiniMax-API. |
| `KAESO_PROVIDERS_ELEVENLABS_BASE_URL`<br>`providers.elevenlabs.base_url` | Text | `https://api.elevenlabs.io` | Basis-URL der ElevenLabs-API. |
| `KAESO_PROVIDERS_GOOGLE_BASE_URL`<br>`providers.google.base_url` | Text | `https://generativelanguage.googleapis.com` | Basis-URL der Google-AI-Studio-API. |
| `KAESO_PROVIDERS_GEMINI_AGENT_PLATFORM_BASE_URL`<br>`providers.gemini-agent-platform.base_url` | Text | `https://aiplatform.googleapis.com` | Basis-URL der Gemini-Enterprise-Agent-Platform-API. |
| `KAESO_PROVIDERS_FIREWORKS_AI_BASE_URL`<br>`providers.fireworks-ai.base_url` | Text | `https://api.fireworks.ai/inference` | Basis-URL der Fireworks-AI-API. |
| `KAESO_PROVIDERS_NEBIUS_BASE_URL`<br>`providers.nebius.base_url` | Text | `https://api.tokenfactory.nebius.com` | Basis-URL der Nebius-Token-Factory-API. |
| `KAESO_PROVIDERS_SAMBANOVA_BASE_URL`<br>`providers.sambanova.base_url` | Text | `https://api.sambanova.ai` | Basis-URL der SambaNova-API. |
| `KAESO_PROVIDERS_SCALEWAY_BASE_URL`<br>`providers.scaleway.base_url` | Text | `https://api.scaleway.ai` | Basis-URL der Scaleway-API. |
| `KAESO_PROVIDERS_HUGGINGFACE_BASE_URL`<br>`providers.huggingface.base_url` | Text | `https://router.huggingface.co` | Basis-URL der Hugging-Face-API. |
| `KAESO_PROVIDERS_NVIDIA_BASE_URL`<br>`providers.nvidia.base_url` | Text | `https://integrate.api.nvidia.com` | Basis-URL der NVIDIA-API. |
| `KAESO_PROVIDERS_BASETEN_BASE_URL`<br>`providers.baseten.base_url` | Text | `https://inference.baseten.co` | Basis-URL der Baseten-API. |
| `KAESO_PROVIDERS_SILICONFLOW_BASE_URL`<br>`providers.siliconflow.base_url` | Text | `https://api.siliconflow.com` | Basis-URL der SiliconFlow-API. |
| `KAESO_PROVIDERS_STANDARDCOMPUTE_BASE_URL`<br>`providers.standardcompute.base_url` | Text | `https://api.stdcmpt.com` | Basis-URL der Standard-Compute-API. |
| `KAESO_PROVIDERS_CLOUDFLARE_AI_GATEWAY_BASE_URL`<br>`providers.cloudflare-ai-gateway.base_url` | Text | `https://api.cloudflare.com` | Basis-URL der Cloudflare-AI-Gateway-API. |
| `KAESO_PROVIDERS_PERPLEXITY_BASE_URL`<br>`providers.perplexity.base_url` | Text | `https://api.perplexity.ai` | Basis-URL der Perplexity-API. |
| `KAESO_PROVIDERS_TYPESAFE_BASE_URL`<br>`providers.typesafe.base_url` | Text | `https://api.typesafe.ai` | Basis-URL der TypeSafe-API. |
| `KAESO_PROVIDERS_DEEPINFRA_BASE_URL`<br>`providers.deepinfra.base_url` | Text | `https://api.deepinfra.com` | Basis-URL der DeepInfra-API. |
| `KAESO_PROVIDERS_UPSTAGE_BASE_URL`<br>`providers.upstage.base_url` | Text | `https://api.upstage.ai` | Basis-URL der Upstage-API. |
| `KAESO_PROVIDERS_IONOS_BASE_URL`<br>`providers.ionos.base_url` | Text | `https://openai.inference.de-txl.ionos.com` | Basis-URL der IONOS-AI-Model-Hub-API. |
| `KAESO_PROVIDERS_NOVITA_AI_BASE_URL`<br>`providers.novita-ai.base_url` | Text | `https://api.novita.ai/openai` | Basis-URL der Novita-AI-API. |
| `KAESO_PROVIDERS_VOLCENGINE_BASE_URL`<br>`providers.volcengine.base_url` | Text | `https://ark.cn-beijing.volces.com/api/v3` | Basis-URL der Volcengine-Ark-API. |
| `KAESO_PROVIDERS_OVHCLOUD_BASE_URL`<br>`providers.ovhcloud.base_url` | Text | `https://oai.endpoints.kepler.ai.cloud.ovh.net` | Basis-URL der OVHcloud-AI-Endpoints-API. |
| `KAESO_PROVIDERS_STEPFUN_AI_BASE_URL`<br>`providers.stepfun-ai.base_url` | Text | `https://api.stepfun.ai` | Basis-URL der StepFun-API. |
| `KAESO_PROVIDERS_TENCENT_TOKENHUB_BASE_URL`<br>`providers.tencent-tokenhub.base_url` | Text | `https://tokenhub.tencentmaas.com` | Basis-URL der Tencent TokenHub-API. |
| `KAESO_PROVIDERS_VENICE_BASE_URL`<br>`providers.venice.base_url` | Text | `https://api.venice.ai/api` | Basis-URL der Venice-API. |
| `KAESO_PROVIDERS_AMAZON_BEDROCK_BASE_URL`<br>`providers.amazon-bedrock.base_url` | Text | `https://bedrock-runtime.us-east-1.amazonaws.com` | Basis-URL der Amazon-Bedrock-API. |
| `KAESO_PROVIDERS_AZURE_BASE_URL`<br>`providers.azure.base_url` | Text | `https://openai.azure.com` | Wohin Kaeso jede Azure-Anfrage statt an den Ressourcen-Endpunkt des Schlüssels schickt, etwa an ein API-Gateway vor Azure; ungenutzt, solange der Standard gilt. |
| `KAESO_PROVIDERS_VOYAGE_BASE_URL`<br>`providers.voyage.base_url` | Text | `https://ai.mongodb.com` | Basis-URL der Voyage-AI-API. |
| `KAESO_PROVIDERS_JINA_BASE_URL`<br>`providers.jina.base_url` | Text | `https://api.jina.ai` | Basis-URL der Jina-AI-API. |
| `KAESO_PROVIDERS_FAL_BASE_URL`<br>`providers.fal.base_url` | Text | `https://queue.fal.run` | Basis-URL der fal-API. |
| `KAESO_PROVIDERS_REPLICATE_BASE_URL`<br>`providers.replicate.base_url` | Text | `https://api.replicate.com` | Basis-URL der Replicate-API. |
| `KAESO_PROVIDERS_DEEPGRAM_BASE_URL`<br>`providers.deepgram.base_url` | Text | `https://api.deepgram.com` | Basis-URL der Deepgram-API. |
| `KAESO_PROVIDERS_CARTESIA_BASE_URL`<br>`providers.cartesia.base_url` | Text | `https://api.cartesia.ai` | Basis-URL der Cartesia-API. |
| `KAESO_PROVIDERS_QIANFAN_BASE_URL`<br>`providers.qianfan.base_url` | Text | `https://qianfan.baidubce.com/v2` | Basis-URL der Baidu-Qianfan-API. |
| `KAESO_PROVIDERS_ASSEMBLYAI_BASE_URL`<br>`providers.assemblyai.base_url` | Text | `https://sync.assemblyai.com` | Basis-URL der AssemblyAI-API. |
| `KAESO_AWS_AMBIENT_CREDENTIALS`<br>`aws.ambient_credentials` | Bool | `false` | Instanz-Admins erlauben, Amazon-Bedrock-Schlüssel hinzuzufügen, die sich mit der eigenen AWS-Identität des Gateways anmelden: seiner `AWS_*`-Umgebung, einem Web-Identity-Token, der Container-Rolle auf ECS oder EKS oder der Instanzrolle auf EC2, optional mit einer weiteren angenommenen Rolle. Standardmäßig aus, da ein solcher Schlüssel einer Organisation die Rolle des Gateways überlässt. |
| `KAESO_UPSTREAM_CONNECT_TIMEOUT`<br>`upstream.connect_timeout` | Text | `10s` | Zeit für den Verbindungsaufbau zu einem Anbieter, TCP und TLS; höchstens 24h. |
| `KAESO_UPSTREAM_REQUEST_TIMEOUT`<br>`upstream.request_timeout` | Text | `600s` | Gesamtzeit einer Anbieter-Anfrage ohne Streaming; höchstens 24h. |
| `KAESO_UPSTREAM_FIRST_BYTE_TIMEOUT`<br>`upstream.first_byte_timeout` | Text | `60s` | Streaming: Zeit bis zum ersten Byte des Anbieters; höchstens 24h. |
| `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT`<br>`upstream.stream_idle_timeout` | Text | `300s` | Streaming: längste Stille zwischen zwei Chunks; höchstens 24h. |

Ein Modell im Katalog eines Projekts kann eigene Zeitlimits festlegen ([Modelle und Aliasse](../console/models-and-aliases.md)), und eine Anfrage kann sie mit `kaeso-timeout` verkürzen ([Zeitlimits](../api/model-api.md#zeitlimits)).

Das Gateway ruft Anbieter über den Proxy in `HTTPS_PROXY` auf (oder `HTTP_PROXY` für `http`-Basis-URLs, oder `ALL_PROXY`), wenn seine Umgebung einen setzt, außer für die Hosts in `NO_PROXY`. Der Proxy sieht die Anbieter-Schlüssel von `http`-Aufrufen, verwenden Sie über ihn also `https`-Basis-URLs. Eigene Anbieter sind die Ausnahme: Das Gateway ruft sie direkt auf ([Eigene Anbieter](#eigene-anbieter)).

### Eigene Anbieter

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_CUSTOM_PROVIDERS_ENABLED`<br>`custom_providers.enabled` | bool | `true` | Organisations-Admins dürfen eigene Anbieter hinzufügen, etwa ein selbst betriebenes vLLM oder einen internen Proxy ([Eigene Anbieter](../console/custom-providers.md)). `false` lehnt Anfragen an die hinzugefügten ab und behält sie. |
| `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS`<br>`custom_providers.allowed_networks` | text | — | Kommagetrennte private, Loopback- oder andere nicht öffentliche Netze, die eigene Anbieter erreichen dürfen, etwa `10.0.0.0/8` oder `127.0.0.1/32`. Reines `http` erreicht nur diese. |

Die Basis-URL eines eigenen Anbieters wählt ein Organisations-Admin, also überwacht das Gateway, wohin es sich verbindet. Für jede Verbindung löst es den Namen des Hosts auf und prüft jede Adresse. Private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen lehnt es ab, außer `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` nennt ihr Netz. Löst ein Name später zu einer anderen Adresse auf, wird sie bei der nächsten Verbindung erneut geprüft. Link-Local- und Cloud-Metadaten-Adressen wie `169.254.169.254` bleiben abgelehnt, auch wenn ein genanntes Netz sie umfasst.

### MCP-Server

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_MCP_SERVERS_ALLOWED_NETWORKS`<br>`mcp_servers.allowed_networks` | text | — | Kommagetrennte private, Loopback- oder andere nicht öffentliche Netze, in denen MCP-Server erreicht werden dürfen, etwa `10.0.0.0/8`. Reines `http` erreicht nur diese. |
| `KAESO_MCP_SERVERS_SYNC_INTERVAL`<br>`mcp_servers.sync_interval` | text | `15m` | Wie oft das Gateway jeden MCP-Server nach seinen Tools fragt, um neue, geänderte und entfernte zu finden. Mindestens eine Minute: Ein kürzeres Intervall hält das Gateway beim Start an. |
| `KAESO_MCP_PORTAL_RESPONSE_LIMIT`<br>`mcp_portal.response_limit` | text | `4MiB` | Größte Antwort auf einen Tool-Aufruf, die das MCP-Portal eines Projekts weitergibt. Eine größere beendet den Aufruf mit einem Fehler. |
| `KAESO_MCP_PORTAL_CALL_TIMEOUT`<br>`mcp_portal.call_timeout` | text | `60s` | Wie lange das MCP-Portal eines Projekts darauf wartet, dass ein MCP-Server einen Tool-Aufruf beendet. 1s bis 1h. |

Die Adresse eines MCP-Servers wählt ein Organisations-Admin, also überwacht das Gateway sie wie die eines eigenen Anbieters: Jede Verbindung, auch Anmelde- und Metadaten-Anfragen, prüft es nach der DNS-Auflösung, und private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen lehnt es ab, außer `KAESO_MCP_SERVERS_ALLOWED_NETWORKS` nennt ihr Netz. Weiterleitungen folgt es nie. Link-Local- und Cloud-Metadaten-Adressen bleiben abgelehnt, auch wenn ein genanntes Netz sie umfasst.

Das Gateway folgt außerdem keinen Weiterleitungen eines eigenen Anbieters und ruft ihn ohne den Proxy in `HTTPS_PROXY` auf, weil ein Proxy den Namen an diesen Prüfungen vorbei auflösen würde. Erlauben Sie ein Netz nur, wo jeder Organisations-Admin die Server darin über das Gateway erreichen darf. Für ein vLLM auf demselben Host wie die Container des Gateways nennen Sie das Docker-Netz, etwa `172.16.0.0/12`.

### Webhooks

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_WEBHOOKS_ALLOWED_NETWORKS`<br>`webhooks.allowed_networks` | Text | — | Durch Kommas getrennte private, Loopback- oder andere nicht öffentliche Netze, an die [Webhooks](../console/webhooks.md) zustellen dürfen, etwa `10.20.0.0/16`, über `http` oder `https`. Andere Webhooks brauchen eine öffentliche `https`-Adresse. |

Die Adresse eines Webhooks wählt ein Admin der Organisation, daher schützt das Gateway sie wie die eines MCP-Servers: Jede Verbindung wird nach der DNS-Auflösung geprüft, private, Loopback-, Link-local- und Cloud-Metadaten-Adressen werden abgelehnt, außer ein aufgeführtes Netz deckt sie ab, und Link-local- und Cloud-Metadaten-Adressen bleiben auch dann abgelehnt. Zustellungen gehen ohne den Proxy in `HTTPS_PROXY` und folgen keinen Weiterleitungen.

### Guardrails

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_GUARDRAILS_ALLOWED_NETWORKS`<br>`guardrails.allowed_networks` | text | — | Kommagetrennte private, Loopback- oder andere nicht öffentliche Netze, in denen [Guardrails](../console/guardrails.md) erreichbar sein dürfen, etwa `10.0.0.0/8`. Einfaches `http` erreicht nur diese. |

Die Adresse einer Guardrail wählt ein Organisations-Admin, deshalb schützt das Gateway sie wie die eines MCP-Servers: Jede Verbindung wird nach der DNS-Auflösung geprüft, private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen werden abgelehnt, sofern `KAESO_GUARDRAILS_ALLOWED_NETWORKS` ihr Netz nicht nennt, und Weiterleitungen werden nie befolgt.

### Streams an Apps

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_STREAMS_KEEPALIVE_INTERVAL`<br>`streams.keepalive_interval` | Text | `15s` | Nach so langer Zeit ohne Ausgabe ein Keepalive in einen offenen Stream schreiben, damit Proxys die Verbindung halten ([Lange Streams](domains-and-tls.md#lange-streams)). `0s` schaltet diese ab; Keepalives anstelle von Inhalten, die das Format der App nicht zeigen kann, kommen weiterhin ([Streaming](../api/model-api.md#streaming)). Sonst 1s bis 300s. |
| `KAESO_STREAMS_MAX_DURATION`<br>`streams.max_duration` | Text | `0s` | Wie lange eine gestreamte Antwort höchstens laufen darf, bevor das Gateway sie mit einem Fehler-Event beendet. `0s` setzt keine Grenze. |
| `KAESO_STREAMS_MAX_BYTES`<br>`streams.max_bytes` | Text | `0` | Wie viele Bytes, etwa `64MiB`, eine gestreamte Antwort höchstens an die App schreiben darf, bevor das Gateway sie mit einem Fehler-Event beendet. `0` setzt keine Grenze. |

### Kontinuität des Reasonings

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_CONTINUITY_REASONING_TTL`<br>`continuity.reasoning_ttl` | Text | `1h` | Wie lange das Gateway das Reasoning eines Modells vor einem Tool-Aufruf aufbewahrt, für eine OpenAI-Chat-Completions- oder Gemini-App, deren Modell ein anderes Format spricht. Für eine OpenAI-Responses-App, die kein `store: false` sendet, bewahrt es das Reasoning vor einem Tool-Aufruf auf und den Text, wo das Projekt beim Anbieter gespeicherte Antworten erlaubt. Mit dem Hauptschlüssel verschlüsselt und nur an Anfragen mit demselben API-Schlüssel zurückgegeben. `0s` schaltet es ab; sonst 1m bis 24h. |

[Formatübersetzung](../concepts/format-translation.md#chat-completions) erklärt, wie das Gateway es aufbewahrt.

### Antwort-Cache

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_RESPONSE_CACHE_ENABLED`<br>`response_cache.enabled` | bool | `true` | Projekte dürfen den [Antwort-Cache](../console/response-cache.md) einschalten. `false` hält ihn in jedem Projekt aus und speichert nichts. |
| `KAESO_RESPONSE_CACHE_MAX_ENTRY_SIZE`<br>`response_cache.max_entry_size` | Text | `1MiB` | Größte Antwort, die der Cache behält. Eine größere wird trotzdem geliefert, aber nicht gecacht. |
| `KAESO_RESPONSE_CACHE_MEMORY_SHARE`<br>`response_cache.memory_share` | Ganzzahl | `50` | Prozent von `maxmemory` in Valkey, ab dem der Cache keine neuen Antworten mehr speichert, damit Zähler der Limits immer Platz haben; 1 bis 90. Wird ignoriert, wenn Valkey kein `maxmemory` setzt. |

Gecachte Antworten bleiben in Valkey, bis die Dauer ihres Projekts abläuft. Das mitgelieferte Valkey lehnt Schreibvorgänge ab, wenn es voll ist. Geben Sie ihm also mit `VALKEY_MAXMEMORY` mehr Speicher, bevor Sie den Anteil erhöhen.

### Anfrage- und Antwortkörper

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_BODY_LIMITS_MODEL_API`<br>`body_limits.model_api` | Text | `32MiB` | Größter Anfragekörper der Modell-API und der Chat-Anfragen des Playground. Er entspricht der 32-MB-Grenze von Anthropic für Anfragen, sodass lange Agent-Unterhaltungen mit Bildern und Dokumenten hineinpassen; senken Sie ihn, um den Speicher pro Anfrage klein zu halten. Ein mit `Content-Encoding: gzip` oder `zstd` gesendeter Body zählt mit seiner entpackten Größe, für diese Grenze ebenso wie für die Bild- und Audiogrenzen. |
| `KAESO_BODY_LIMITS_IMAGES`<br>`body_limits.images` | Text | `64MiB` | Größter Anfrage-Body der Bild-Endpunkte und der Bildanfragen des Playground, Uploads eingeschlossen. OpenAI nimmt in einer Bearbeitung bis zu 16 Bilder von je 50 MB; erhöhen Sie den Wert für große Uploads und denken Sie an den Speicher jeder Anfrage, denn ein Upload wird gehalten, während er übersetzt wird. |
| `KAESO_BODY_LIMITS_AUDIO`<br>`body_limits.audio` | Text | `26MiB` | Größter Anfrage-Body der Endpunkte für Transkription und Übersetzung, der Transkriptionen des Playground und jedes Uploads an die Endpunkte von ElevenLabs, etwa Speech to Text und Stimmwechsel, der Upload eingeschlossen. OpenAI nimmt Audiodateien bis 25 MB; erhöhen Sie den Wert für Anbieter mit größeren Dateien, etwa Groqs 100 MB im bezahlten Tarif, und denken Sie daran, dass ein Upload gehalten wird, während er übersetzt wird. |
| `KAESO_BODY_LIMITS_DECISIONS`<br>`body_limits.decisions` | Text | `64MiB` | Größter Anfrage-Body der Entscheidungs-Endpunkte `/v1/decisions`, `/v1/systemone` und `/v1beta/decisions`, Bilder eingeschlossen. Gemini nimmt bis zu 100 MB eingebettete Medien, TypeSafe 32 MiB; ein Body wird gehalten, während er übersetzt wird. |
| `KAESO_BODY_LIMITS_IN_FLIGHT`<br>`body_limits.in_flight` | Text | `512MiB` | Speicher, den Modell-API und Playground gleichzeitig zum Übersetzen von Anfragen nutzen dürfen, geschätzt aus jedem Körper, wie er ankommt, und aus seinen Nachrichten, Blöcken und Werkzeugen. Eine Anfrage hält ihre Schätzung, während sie decodiert und codiert wird, danach bis zu ihrem Ende nur, was belegt bleibt: ihre decodierte Anfrage samt Nachrichten, Blöcken, Werkzeugen und Token-IDs, eine zweite Kopie davon, solange der Anbieter noch gebeten werden kann, ihre Eingabe-Token zu zählen, den an den Anbieter gesendeten Körper, bis er antwortet, und, solange Inhalte protokolliert werden, noch einmal die Größe ihres Körpers für ihren Protokolleintrag. Ein Schlüssel hält höchstens ein Viertel, und eine größere Anfrage nimmt das Viertel. Eine Anfrage, die binnen 10 Sekunden keinen Platz findet, erhält 503 mit `Retry-After: 10`, im Anthropic-Format 529. Die Antworten der Anbieter haben noch einmal so viel für sich: Eine ganz gelesene Antwort oder ein Stream, während er eintrifft, belegt das Vierfache seiner Größe, bis die Anfrage endet. Eine Antwort, die innerhalb von 10 Sekunden keinen Platz findet, erhält 503, und ein Stream, der mehr als den ganzen Speicher belegen würde, endet mit einem Fehlerereignis. |
| `KAESO_BODY_LIMITS_PLATFORM_API`<br>`body_limits.platform_api` | Text | `1MiB` | Größter Anfragekörper der Platform API, Sprach-, Sound-, Musik- und Video-Prompts des Playground eingeschlossen; seine Chats, Bilder und Transkripte nehmen die Grenzen der Modell-API. |
| `KAESO_BODY_LIMITS_PROVIDER_RESPONSE`<br>`body_limits.provider_response` | Text | `128MiB` | Größter Antwortkörper, den das Gateway ohne Streaming von einem Anbieter liest. Ein größerer lässt die Anfrage mit 502 scheitern. |

### Anfrageprotokolle

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_LOGS_BUFFER_SIZE`<br>`logs.buffer_size` | Text | `256MiB` | Speicher für Zeilen der Anfrageprotokolle, die auf ClickHouse warten. Darüber hinaus fallen die ältesten Zeilen weg. |
| `KAESO_LOGS_FLUSH_INTERVAL`<br>`logs.flush_interval` | Text | `1s` | Wie oft das Gateway wartende Zeilen nach ClickHouse schreibt. |
| `KAESO_LOGS_FLUSH_ROWS`<br>`logs.flush_rows` | Ganzzahl | `5000` | Wartende Zeilen schreiben, sobald so viele warten, mindestens 1. |

### Nutzungs-Spool

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_USAGE_SPOOL_DIR`<br>`usage.spool_dir` | Text | `/var/lib/kaeso/spool` | Ordner, in dem das Gateway die Nutzung protokolliert, die es noch nicht nach PostgreSQL geschrieben hat, für das nächste Gateway, das nach seinem Stopp oder Abbruch startet: ein absoluter Pfad oder `off`. |

Das Gateway schreibt die gezählte Nutzung alle 10 Sekunden nach PostgreSQL, und jede Sekunde, sobald es stoppt. Bis dahin kommt die Nutzung jeder Anfrage innerhalb von 50 Millisekunden zusätzlich in ein Journal in diesem Ordner, auf die Festplatte synchronisiert, in einem eigenen Ordner des Gateways, den es gesperrt hält, solange es läuft. Am Ende eines Stopps versucht es PostgreSQL bis zu 10 Sekunden lang weiter, neben dem letzten Schreiben der Anfrageprotokolle. Nutzung, die PostgreSQL dann noch nicht angenommen hat, weil es nicht erreichbar ist oder ein Schreibvorgang kollidiert, bleibt im Journal. Ein Gateway, das abgebrochen wird, durch `SIGKILL` oder weil sein Speicher ausgeht, hinterlässt sein Journal ebenfalls und verliert höchstens die Nutzung seiner letzten 50 Millisekunden. Das nächste Gateway, das mit dem Ordner startet, schreibt im Hintergrund, was nicht mehr laufende Gateways dort hinterlassen haben, und entfernt ihre Journale; das Journal eines Gateways, das noch läuft, bleibt seines. PostgreSQL behält die ID jedes Schreibvorgangs von Nutzung 30 Tage lang, sodass Nutzung, die zwei Gateways schreiben oder die ein Gateway kurz vor seinem Stopp geschrieben hat, einmal zählt. Solange PostgreSQL nicht erreichbar ist, wartet die inzwischen gezählte Nutzung als ein Schreibvorgang, sodass das Journal mit der Zahl der genutzten Projekte, Schlüssel und Modelle wächst, nicht mit der Zahl der Anfragen.

| Vorlage | Spool |
| --- | --- |
| Compose-Paket, Coolify, Dokploy, CapRover | Das Volume `kaeso_gateway_spool` (CapRover: `<app>-gateway-spool`), das alle Gateways teilen |
| [Kubernetes](platforms/kubernetes.md#nutzungs-spool) | Ein eigener Ordner des Pods, außer `gateway.usageSpool.existingClaim` nennt einen Claim |
| AWS, Google Cloud, Fly.io, Render, Railway, DigitalOcean | `off`: Dort überdauert keine Festplatte die Instanz. Binden Sie ein Volume ein und richten Sie den Ordner darauf, um ihn einzuschalten |

Ist der Spool aus oder kann das Gateway den Ordner nicht schreiben, geht Nutzung verloren, die PostgreSQL am Ende eines Stopps nicht angenommen hat, und ein abgebrochenes Gateway verliert die Nutzung von bis zu seinen letzten 10 Sekunden. Das Gateway protokolliert, wie viele Zeilen es sind, und zählt sie in `kaeso_usage_rows_dropped_total`, und eines, das den Ordner nicht schreiben kann, meldet das bei jedem Start in seinem Log ([Metriken](monitoring.md#metriken)). Spool-Dateien enthalten Zählungen der Nutzung mit IDs von Projekt, Schlüssel und Mitglied, nie Inhalte von Anfragen.

### Traces

Das Gateway kann von jeder Modellanfrage und jedem MCP-Tool-Aufruf einen Trace an einen OpenTelemetry-Collector senden ([Traces](monitoring.md#traces)).

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_OTEL_ENDPOINT`<br>`otel.endpoint` | Text | — | Die OTLP/HTTP-Adresse eines Collectors, etwa `http://otel-collector:4318`. Das Gateway sendet JSON an ihr `/v1/traces` oder an die Adresse selbst, wenn sie auf `/v1/traces` endet, über den Proxy in `HTTPS_PROXY`, wenn einer gesetzt ist. Nicht gesetzt oder leer sendet es keine Traces. |
| `KAESO_OTEL_HEADERS`<br>`otel.headers` | Text, geheim | — | Header für den Collector, als durch Kommas getrennte Paare `name=value`, etwa `authorization=Bearer%20<token>`. Ein Wert darf prozentkodiert sein, wie in `OTEL_EXPORTER_OTLP_HEADERS`. |
| `KAESO_OTEL_SERVICE_NAME`<br>`otel.service_name` | Text | `kaeso-gateway` | Der `service.name` der Traces. |
| `KAESO_OTEL_CONTENT`<br>`otel.content` | Bool | `false` | Fügt dem Trace den Prompt und die Antwort hinzu, nur bei Anfragen, deren Inhalt das Anfrageprotokoll behält. Bilder, Audio und Dateien werden nie exportiert. |
| `KAESO_OTEL_SAMPLE_RATIO`<br>`otel.sample_ratio` | Text | `1.0` | Der Anteil der Anfragen ohne `traceparent`, die einen Trace bekommen, von `0` bis `1`. Eine Anfrage mit einem folgt der Wahl der App. |
| `KAESO_OTEL_BUFFER_SIZE`<br>`otel.buffer_size` | Ganzzahl | `20000` | Spans, die auf den Collector warten, mindestens 1. Darüber hinaus fallen die ältesten weg. |
| `KAESO_OTEL_FLUSH_INTERVAL`<br>`otel.flush_interval` | Text | `5s` | Wie oft das Gateway wartende Spans sendet, von `100ms` bis `5m`. Ein voller Stapel von 512 geht sofort. |

### Standards der Instanz

Diese Einstellungen legen nur die Anfangswerte einer neuen Installation fest. Danach ändern Instanz-Admins sie über die Platform API oder in der Konsole: unter **Instanz** › **Allgemein**, die Aufbewahrung unter **Instanz** › **Protokollierung**. Die gespeicherten Werte haben Vorrang.

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_INSTANCE_ORG_CREATION`<br>`instance.org_creation` | Text | `instance_admins` | Wer Organisationen anlegen darf: `instance_admins` oder `everyone`. |
| `KAESO_INSTANCE_ACCOUNT_CREATION`<br>`instance.account_creation` | Text | `invitation_only` | Wer ohne Einladung ein Konto anlegen darf: `invitation_only` oder `everyone`. |
| `KAESO_INSTANCE_METADATA_RETENTION_DAYS`<br>`instance.metadata_retention_days` | Ganzzahl | `90` | Tage, die neue Organisationen Metadaten der Anfrageprotokolle aufbewahren, mindestens 1 und höchstens das Maximum unten. |
| `KAESO_INSTANCE_CONTENT_RETENTION_DAYS`<br>`instance.content_retention_days` | Ganzzahl | `30` | Tage, die neue Organisationen Inhalte der Anfrageprotokolle aufbewahren, mindestens 1 und nie länger als die Metadaten. |
| `KAESO_INSTANCE_MAX_METADATA_RETENTION_DAYS`<br>`instance.max_metadata_retention_days` | Ganzzahl | `3650` | Längste Aufbewahrung von Metadaten, die eine Organisation wählen darf, höchstens 36500 Tage. |
| `KAESO_INSTANCE_MAX_CONTENT_RETENTION_DAYS`<br>`instance.max_content_retention_days` | Ganzzahl | `3650` | Längste Aufbewahrung von Inhalten, die eine Organisation wählen darf, höchstens 36500 Tage. |
| `KAESO_INSTANCE_ORG_DELETION`<br>`instance.org_deletion` | Bool | `true` | Ob sich Organisationen löschen lassen. |
| `KAESO_INSTANCE_ORG_DELETION_GRACE_DAYS`<br>`instance.org_deletion_grace_days` | Ganzzahl | `7` | Tage, die eine gelöschte Organisation wiederherstellbar und schreibgeschützt bleibt, bevor sie endgültig entfernt wird, 1 bis 90. |
| `KAESO_INSTANCE_TIMEZONE`<br>`instance.timezone` | Text | `UTC` | Die IANA-Zeitzone einer neuen Installation, etwa `Europe/Berlin`: Die Konsole zeigt jede Zeit darin, und das Update-Fenster richtet sich danach. Die Einrichtungsseite setzt sie auf die Zeitzone des ersten Benutzers; Instanz-Admins ändern sie später in den Instanzeinstellungen. |

In der Konsole können Instanz-Admins das Anlegen von Konten und Organisationen außerdem auf bestimmte E-Mail-Domains beschränken.

### Logging

| Variable<br>TOML-Schlüssel | Typ | Standard | Was sie bewirkt |
| --- | --- | --- | --- |
| `KAESO_LOG_LEVEL`<br>`log.level` | Text | `info,sqlx=warn` | Log-Level oder Filter, etwa `info` oder `info,kaeso_server=debug`. |
| `KAESO_LOG_FORMAT`<br>`log.format` | Text | `json` | `json` für strukturierte Logs, `text` für die Entwicklung. |

## Anbietereinstellungen

Jeder Anbieter hat eigene Einstellungen, benannt nach seiner ID: den TOML-Schlüssel `providers.<id>.<field>` und die Variable `KAESO_PROVIDERS_<ID>_<FIELD>`, mit der ID in Großbuchstaben und jedem `-` als `_`. Jeder Anbieter, den Kaeso aufruft, hat ein Feld, `base_url` ([Aufrufe an Anbieter](#aufrufe-an-anbieter)). Eine Basis-URL ändert, wohin Anfragen gehen, nicht den Katalog: Modelle und Preise bleiben die von KPMR für die Standardregion des Anbieters. Kosten und Budgets eines Anbieters, der auf eine andere Region zeigt, etwa die China-Region von QwenCloud (`alibaba-cn` in KPMR) oder den US-Endpunkt von xAI, der 10 % mehr kostet, nutzen daher die Preise der Standardregion. Setzen Sie die Preise dieser Region als [Overrides](../console/models-and-aliases.md#werte-eines-modells-ändern) der Modelle, die Sie nutzen. Bei Gemini Enterprise Agent Platform ruft die Voreinstellung den Standort jedes Dienstkonto-Schlüssels an dessen eigenem Host auf; jede andere Basis-URL, etwa ein Private-Service-Connect-Endpunkt, bedient jeden Standort so, wie sie ist. Bei Amazon Bedrock ruft die Voreinstellung die Region jedes Schlüssels an deren eigenem Runtime-Host auf; jede andere Basis-URL, etwa ein VPC-Endpunkt, bedient jede Region so, wie sie ist.

Eine Anbieter-ID besteht aus Kleinbuchstaben und Ziffern mit einzelnen Bindestrichen dazwischen. Eine Anbieter-Variable oder -Tabelle mit einer anderen ID, oder mit der ID eines Anbieters, den Kaeso nicht aufruft, hält das Gateway beim Start an. Die Meldung nennt sie und listet die Anbieter auf.

## Drosselung von API-Schlüsseln

Das Gateway zählt fehlgeschlagene Abfragen von API-Schlüsseln und Access-Tokens von Agenten je Client-Adresse in Valkey, über beide APIs und den [MCP-Server](../api/mcp.md), damit ein Client, der Schlüssel errät, PostgreSQL nicht beschäftigt hält. Nach `KAESO_KEY_FAILURES_PER_ADDRESS` Fehlschlägen innerhalb von `KAESO_KEY_FAILURES_WINDOW` ist die Adresse bis zum Ende des Zeitfensters gesperrt. Jeder Schlüssel von dort, der nicht im Speicher liegt, und jedes Access-Token erhalten dann 429 mit `Retry-After`, im Format der jeweiligen API.

- Es zählen nur wohlgeformte Schlüssel, die zu keinem Schlüssel passen. Ein fehlerhafter Wert, ein deaktivierter oder abgelaufener Schlüssel und ein unbekannter Schlüssel, der binnen 30 Sekunden wiederkommt, zählen nicht.
- Gültige Schlüssel zählen nie. Ein Schlüssel, den die Instanz in den letzten 30 Sekunden verwendet hat, funktioniert auch von einer gesperrten Adresse; andere gültige Schlüssel warten das Zeitfenster ab.
- IPv6-Adressen zählen je /64.
- Hinter einem Proxy kommt die Client-Adresse nur dann aus `X-Forwarded-For`, wenn der Proxy in `KAESO_TRUSTED_PROXIES` steht. Sonst teilen sich alle Clients das Kontingent des Proxys.
- Docker Desktop, Colima und rootless Docker leiten veröffentlichte Ports über einen eigenen Proxy weiter. Caddy sieht dann jeden Client unter einer Adresse, und alle Clients teilen sich ein Kontingent. Damit das Limit je Client gilt, betreiben Sie Kaeso auf Docker Engine mit Root-Netzwerk.
- Solange Valkey nicht erreichbar ist, werden Fehlschläge nicht gezählt.

Jede Sperre erhöht `kaeso_key_failure_blocks_total` und protokolliert `too many failed API key lookups from one address` mit der Adresse ([Zustand und Metriken](monitoring.md)).
