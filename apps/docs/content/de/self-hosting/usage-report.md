---
title: Was Kaeso nach Hause sendet
description: Der anonyme tägliche Nutzungsbericht, Feld für Feld, wie eine Installation ihm zustimmt, was gespeichert bleibt und wie Sie ihn ausschalten.
order: 19
---

Einmal am Tag sendet das Gateway `update.kaeso.app` einen kurzen anonymen Bericht: welche Version läuft, wie sie läuft und wie viel sie ungefähr genutzt wird. Die Entwickler von Kaeso sehen daran, welche Versionen noch im Einsatz sind, und wissen so, wie lange ältere Versionen Korrekturen brauchen. Er enthält nie Namen, Adressen oder Inhalte, und nichts wird gesendet, bevor ein Instanz-Admin oder die Konfiguration zustimmt.

## Was der Bericht enthält

Das ist ein ganzer Bericht. Die Konsole zeigt den, den Ihre Installation als Nächstes sendet, unter **Einstellungen** › **Instanz** › **Updates** › **Anonymer Nutzungsbericht**. Er trägt keine Kennung: Jede Installation sendet einen Bericht pro UTC-Tag, sodass die Berichte eines Tages die Installationen zählen, und nichts unterscheidet zwei Berichte einer Installation von zwei Installationen.

```json
{
  "schema": 2,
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
| `schema` | `2` | Das Format des Berichts. Ein neues Feld bedeutet eine neue Nummer und einen neuen Hinweis an die Instanz-Admins. |
| `version` | Etwa `{{version}}` | Die Kaeso-Version, die das Gateway ausführt. |
| `channel` | `stable`, `prerelease` | Die Releases, die der Installation angeboten werden ([welche Releases](upgrades.md#welche-releases-der-updater-installiert)). |
| `deploy` | `compose`, `helm`, `kubernetes`, `cloud-run`, `ecs`, `fly`, `render`, `railway`, `azure-container-apps`, `other` | Wie Kaeso läuft: `helm` mit dem Helm-Chart; eine Plattform, erkannt an einer Variable, die sie in jedem Container setzt; `compose` mit eingerichtetem Updater, wie der Installer ihn einrichtet; `other` für alles andere. |
| `arch` | `x86_64`, `aarch64`, `other` | Die CPU-Architektur des Gateways. |
| `replicas` | `1`, `2-3`, `4-9`, `10+` | Gateways, die in den letzten 15 Minuten liefen, als Bereich ([mehrere Gateways](scaling.md)). Ein Gateway, das herunterfährt, zählt sofort nicht mehr mit. |
| `requests` | `0`, `1-99`, `100-999`, `1000-9999`, `10000-99999`, `100000-999999`, `1000000-9999999`, `10000000+` | Modellanfragen, die das Gateway am Vortag (UTC) verarbeitet hat, alle Organisationen zusammen, als Bereich. Anfragen, die [externe Quellen](../sources/index.md) nur melden, zählen nicht. |

Für `deploy` liest das Gateway nur, ob diese Variablen gesetzt sind, nie ihre Werte: `K_SERVICE` (Cloud Run), `AWS_EXECUTION_ENV` mit dem Anfang `AWS_ECS_` (Amazon ECS), `FLY_APP_NAME` (Fly.io), `RENDER` mit dem Wert `true` (Render), `RAILWAY_SERVICE_ID` (Railway), `CONTAINER_APP_NAME` (Azure Container Apps) und `KUBERNETES_SERVICE_HOST` (anderes Kubernetes).

## Was er nie enthält

- Eine Kennung der Installation, zufällig oder nicht
- Ihre Domain, öffentliche URL, Hostnamen oder IP-Adressen
- Namen oder IDs von Organisationen, Projekten, Benutzern, Schlüsseln oder Anbietern
- Modelle, Prompts, Antworten, Tool-Aufrufe oder andere Inhalte
- Die genaue Zahl der Anfragen, Tokens oder Kosten
- Die Zeitzone der Installation, ihre Einstellungen oder irgendetwas über die Menschen, die sie nutzen

Die Anfrage trägt `User-Agent: kaeso-gateway` ohne Version (die steht im Bericht) und sonst nichts von Belang: keine Cookies, keine Schlüssel. Wie jede Verbindung kommt sie von der IP-Adresse Ihres Servers. `update.kaeso.app` speichert sie nicht mit dem Bericht.

## Aus, bis Sie zustimmen

Der Bericht ist auf jeder Installation aus, neu oder aktualisiert, bis jemand, der sie betreibt, zustimmt:

- **In der Konsole:** Ein Instanz-Admin wird gefragt, wenn er die Konsole nach der ersten erfolgreichen Anfrage das nächste Mal öffnet, nach „Neu in Kaeso“. Die Frage zeigt den genauen Bericht und hat zwei gleich gewichtete Antworten, **Bericht senden** und **Nicht senden**. Wer sie ohne Antwort schließt, sendet nichts und wird beim nächsten Mal wieder gefragt. Dieselbe Wahl ist der Schalter **Nutzungsbericht senden** unter **Einstellungen** › **Instanz** › **Updates** › **Anonymer Nutzungsbericht**.
- **In der Konfiguration,** für Installationen, bei denen sich niemand anmeldet: `KAESO_USAGE_REPORT=on` in `.env` oder `usage_report = true` in der TOML-Datei ([Konfiguration](configuration.md#updates)). Solange sie gesetzt ist, entscheidet die Konfiguration, und die Konsole zeigt ihre Wahl, ohne zu fragen.

Eine Antwort gilt für den Bericht, wie er ist. Bringt ein Release ein neues Feld, bekommt der Bericht eine neue `schema`-Nummer, es wird nichts gesendet, und Instanz-Admins werden erneut gefragt. Das Audit-Log der Instanz hält jede Antwort fest: wer sie gab, wann und für welches Schema.

Das Gateway protokolliert beim Start eine Zeile: dass der Bericht aus ist und wie man ihn einschaltet, solange niemand geantwortet hat, oder dass er gesendet wird und wie man ihn ausschaltet. Bei jedem gesendeten Bericht kommt eine weitere hinzu.

## Wann er gesendet wird

- Einmal pro UTC-Tag, zu einer zufälligen Zeit vor seiner letzten Stunde, direkt nach einer geplanten Release-Suche, die den Server erreicht hat, über dieselbe Verbindung. Nie, während eine Anfrage beantwortet wird.
- Der erste Bericht geht bei der ersten Release-Suche hinaus, die mindestens 15 Minuten nach dem Start des Gateways stattfindet, sobald ein Instanz-Admin oder die Konfiguration zugestimmt hat. Bis dahin zählt ein Gateway, das es bei einem Neustart oder Update ersetzt hat, nicht mehr mit, auch eines, das ohne Herunterfahren beendet wurde.
- Ein Versuch am Tag. Ein fehlgeschlagener Bericht wird erst am nächsten Tag erneut gesendet; bittet der Server, länger zu warten, wartet das Gateway bis zu einer Woche.
- Mit [mehreren Gateways](scaling.md) sendet ihn eines, das seit mindestens 15 Minuten läuft.

## Ausschalten

Ausschalten ist so einfach wie Einschalten, und jeder dieser Wege stoppt den Bericht sofort:

- **In der Konsole:** Ein Instanz-Admin schaltet **Nutzungsbericht senden** unter **Einstellungen** › **Instanz** › **Updates** › **Anonymer Nutzungsbericht** aus. Das Audit-Log der Instanz hält die Änderung fest.
- **In der Konfiguration:** Setzen Sie `KAESO_USAGE_REPORT=off` in `.env` oder `usage_report = false` in der TOML-Datei und starten Sie das Gateway neu. Das gilt vor der Einstellung in der Konsole, und niemand wird gefragt.
- **Mit ausgeschalteter Release-Suche:** `KAESO_UPDATES_CHECK=false` sendet weder die Suche noch den Bericht ([Installationen ohne Internetzugang](upgrades.md#installationen-ohne-internetzugang)).
- **Mit einem Spiegel:** Zeigt `KAESO_UPDATES_RELEASES_URL` auf Ihren eigenen Spiegel, geht der Bericht stattdessen an dessen `/v1/reports`, und nichts erreicht `update.kaeso.app`. Mit der API von GitHub dort wird kein Bericht gesendet.

```bash
echo "KAESO_USAGE_REPORT=off" >> .env
docker compose up -d --wait
```

Auf Kubernetes setzen Sie `gateway.env.KAESO_USAGE_REPORT` in den Werten des Charts (`on` oder `off`). Auf einer verwalteten Plattform fügen Sie die Variable dem Dienst des Gateways hinzu.

## Was update.kaeso.app speichert

Der Dienst hinter `update.kaeso.app` prüft jeden Bericht gegen die Felder oben und lehnt alles andere ab. Er speichert nur Zahlen. Die IP-Adresse des Clients verwendet er nur im Arbeitsspeicher, um zu begrenzen, wie viele Berichte eine Adresse sendet, und speichert sie nie.

| Was | Wie lange |
| --- | --- |
| Pro Tag: wie viele Berichte eingegangen sind (höchstens einer pro Installation), nach Version und Anfragebereich sowie nach Kanal, `deploy`, `arch` und `replicas`, als Zahlen | 730 Tage |

Die Entwickler lesen diese Zahlen intern. Sie werden weder weitergegeben noch veröffentlicht und mit keinen anderen Daten verbunden. Wie jede Anfrage steht der Bericht mit seiner Adresse 14 Tage im Zugriffsprotokoll des Servers. Die [Datenschutzerklärung](https://kaeso.app/de/datenschutz#nutzungsbericht) von Kaeso ist die verbindliche Beschreibung.

## Warum Bereiche statt genauer Zahlen

Eine auf die Anfrage genaue Tageszahl ist eindeutig genug, um eine Installation von Tag zu Tag zu verfolgen, und wie viel eine Installation genutzt wird, geht nur ihren Betreiber etwas an. Ein Bereich beantwortet die Frage der Entwickler, ob eine Version noch echten Verkehr trägt, ohne beides.

## Nächste Schritte

- [Feedback aus der Konsole](feedback.md): Sehen Sie, was Personen senden, wenn sie Feedback senden drücken.
- [Upgrades](upgrades.md): Aktualisieren Sie Kaeso und wählen Sie, welche Releases angeboten werden.
- [Konfiguration](configuration.md#updates): Legen Sie den Bericht und die Release-Suche in `.env` oder der TOML-Datei fest.
- [Anforderungen](requirements.md#netzwerk): Sehen Sie jede Verbindung, die eine Installation aufbaut.
