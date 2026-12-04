---
title: Was Kaeso nach Hause sendet
description: Der anonyme tägliche Nutzungsbericht, Feld für Feld, wann er gesendet wird, was gespeichert bleibt und wie Sie ihn ausschalten.
order: 8
---

Einmal am Tag sendet das Gateway `update.kaeso.app` einen kurzen anonymen Bericht: welche Version läuft, wie sie läuft und wie viel sie ungefähr genutzt wird. Die Entwickler von Kaeso sehen daran, welche Versionen noch im Einsatz sind, und wissen so, wie lange ältere Versionen Korrekturen brauchen. Er enthält nie Namen, Adressen oder Inhalte, und Sie können ihn ausschalten.

## Was der Bericht enthält

Das ist ein ganzer Bericht. Die Konsole zeigt den, den Ihre Installation als Nächstes sendet, unter **Instanz** › **Updates** › **Anonymer Nutzungsbericht**.

```json
{
  "schema": 1,
  "install_id": "5f0c9a1e5b7d4c2a8e6f1b0d9c7a5e3f",
  "version": "{{version}}",
  "channel": "stable",
  "deploy": "compose",
  "arch": "x86_64",
  "replicas": "1",
  "requests": "1000-9999"
}
```

| Feld | Werte | Was es ist |
| --- | --- | --- |
| `schema` | `1` | Das Format des Berichts. Ein neues Feld bedeutet eine neue Nummer und einen neuen Hinweis an die Instanz-Admins. |
| `install_id` | 32 Hexadezimalzeichen | 128 zufällige Bits, einmal erzeugt und in der Datenbank der Installation gespeichert. Sie sind mit nichts anderem in der Installation verknüpft, und Instanz-Admins ersetzen sie jederzeit. |
| `version` | Etwa `{{version}}` | Die Kaeso-Version, die das Gateway ausführt. |
| `channel` | `stable`, `prerelease` | Die Releases, die der Installation angeboten werden ([welche Releases](upgrades.md#welche-releases-der-updater-installiert)). |
| `deploy` | `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps`, `other` | Wie Kaeso läuft: `helm` mit dem Helm-Chart; eine Plattform, erkannt an einer Variable, die sie in jedem Container setzt; `compose` mit eingerichtetem Updater, wie der Installer ihn einrichtet; `other` für alles andere. |
| `arch` | `x86_64`, `aarch64`, `other` | Die CPU-Architektur des Gateways. |
| `replicas` | `1`, `2-3`, `4-9`, `10+` | Gateways, die in den letzten 15 Minuten liefen, als Bereich ([mehrere Gateways](scaling.md)). |
| `requests` | `0`, `1-99`, `100-999`, `1000-9999`, `10000-99999`, `100000-999999`, `1000000-9999999`, `10000000+` | Modellanfragen, die das Gateway am Vortag (UTC) verarbeitet hat, alle Organisationen zusammen, als Bereich. Anfragen, die [externe Quellen](../sources/index.md) nur melden, zählen nicht. |

Für `deploy` liest das Gateway nur, ob diese Variablen gesetzt sind, nie ihre Werte: `K_SERVICE` (Cloud Run), `AWS_EXECUTION_ENV` mit dem Anfang `AWS_ECS_` (Amazon ECS), `FLY_APP_NAME` (Fly.io), `RENDER` mit dem Wert `true` (Render), `RAILWAY_SERVICE_ID` (Railway), `CONTAINER_APP_NAME` (Azure Container Apps) und `KUBERNETES_SERVICE_HOST` (anderes Kubernetes).

## Was er nie enthält

- Ihre Domain, öffentliche URL, Hostnamen oder IP-Adressen
- Namen oder IDs von Organisationen, Projekten, Benutzern, Schlüsseln oder Anbietern
- Modelle, Prompts, Antworten, Tool-Aufrufe oder andere Inhalte
- Die genaue Zahl der Anfragen, Tokens oder Kosten
- Die Zeitzone der Installation, ihre Einstellungen oder irgendetwas über die Menschen, die sie nutzen

Die Anfrage trägt den `User-Agent` des Gateways (`kaeso-gateway/<version>`) und sonst nichts von Belang: keine Cookies, keine Schlüssel. Wie jede Verbindung kommt sie von der IP-Adresse Ihres Servers. `update.kaeso.app` speichert sie nicht mit dem Bericht.

## Wann er gesendet wird

- Einmal alle 24 Stunden plus bis zu einer zufälligen Stunde, direkt nach einer geplanten Release-Suche, die den Server erreicht hat, über dieselbe Verbindung. Nie, während eine Anfrage beantwortet wird.
- Der erste Bericht wartet eine Woche, nachdem die Installation zum ersten Mal ein Release ausführt, das ihn sendet, nach einem Upgrade wie nach einer Neuinstallation, damit Sie den Hinweis lesen und ihn vorher ausschalten können. Wenn ein Instanz-Admin den Hinweis in der Konsole beantwortet und ihn anlässt, beginnt er sofort.
- Ein Versuch am Tag. Ein fehlgeschlagener Bericht wird erst am nächsten Tag erneut gesendet; bittet der Server, länger zu warten, wartet das Gateway bis zu einer Woche.
- Mit [mehreren Gateways](scaling.md) sendet ihn eines von ihnen.

Das Gateway protokolliert eine Zeile beim Start, solange der Bericht an ist, und eine bei jedem gesendeten Bericht.

## Ausschalten

Jeder dieser Wege stoppt den Bericht:

- **In der Konsole:** Ein Instanz-Admin schaltet **Nutzungsbericht senden** unter **Instanz** › **Updates** › **Anonymer Nutzungsbericht** aus. Das Audit-Log der Instanz hält die Änderung fest.
- **In der Konfiguration:** Setzen Sie `KAESO_USAGE_REPORT=off` in `.env` oder `usage_report = false` in der TOML-Datei ([Konfiguration](configuration.md#updates)) und starten Sie das Gateway neu. Das gilt vor der Einstellung in der Konsole.
- **Mit ausgeschalteter Release-Suche:** `KAESO_UPDATES_CHECK=false` sendet weder die Suche noch den Bericht ([Installationen ohne Internetzugang](upgrades.md#installationen-ohne-internetzugang)).
- **Mit einem Spiegel:** Zeigt `KAESO_UPDATES_RELEASES_URL` auf Ihren eigenen Spiegel, geht der Bericht stattdessen an dessen `/v1/reports`, und nichts erreicht `update.kaeso.app`. Mit der API von GitHub dort wird kein Bericht gesendet.

```bash
echo "KAESO_USAGE_REPORT=off" >> .env
docker compose up -d --wait
```

Auf Kubernetes setzen Sie `gateway.env.KAESO_USAGE_REPORT=off` in den Werten des Charts. Auf einer verwalteten Plattform fügen Sie die Variable dem Dienst des Gateways hinzu.

**Neue Installations-ID** an derselben Stelle ersetzt die ID. Berichte danach lassen sich nicht mit früheren verbinden.

## Was update.kaeso.app speichert

Der Dienst hinter `update.kaeso.app` prüft jeden Bericht gegen die Felder oben und lehnt alles andere ab. Er liest für einen Bericht nie die IP-Adresse des Clients.

| Was | Wie lange |
| --- | --- |
| Pro Installation: ein Hash von `install_id` mit geheimem Schlüssel, der erste und letzte Tag mit Bericht und die Felder ihres letzten Berichts | 90 Tage nach ihrem letzten Bericht |
| Pro Tag: wie viele Installationen berichtet haben, nach Version und Anfragebereich sowie nach Kanal, `deploy`, `arch` und `replicas`, als Zahlen | 730 Tage |

Die Entwickler lesen diese Zahlen intern. Sie werden weder weitergegeben noch veröffentlicht und mit keinen anderen Daten verbunden. Wie jede Anfrage steht der Bericht mit seiner Adresse 14 Tage im Zugriffsprotokoll des Servers. Die [Datenschutzerklärung](https://kaeso.app/de/datenschutz#nutzungsbericht) von Kaeso ist die verbindliche Beschreibung.

## Warum Bereiche statt genauer Zahlen

Eine auf die Anfrage genaue Tageszahl ist eindeutig genug, um eine Installation von Tag zu Tag zu verfolgen, sogar über eine neue Installations-ID hinweg, und wie viel eine Installation genutzt wird, geht nur ihren Betreiber etwas an. Ein Bereich beantwortet die Frage der Entwickler, ob eine Version noch echten Verkehr trägt, ohne beides.

## Nächste Schritte

- [Feedback aus der Konsole](feedback.md): Sehen Sie, was Personen senden, wenn sie Feedback senden drücken.
- [Upgrades](upgrades.md): Aktualisieren Sie Kaeso und wählen Sie, welche Releases angeboten werden.
- [Konfiguration](configuration.md#updates): Legen Sie den Bericht und die Release-Suche in `.env` oder der TOML-Datei fest.
- [Anforderungen](requirements.md#netzwerk): Sehen Sie jede Verbindung, die eine Installation aufbaut.
