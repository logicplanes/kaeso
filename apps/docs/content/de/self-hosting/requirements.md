---
title: Anforderungen
description: Server, Netzwerkzugang und Speicherplatz, die eine Kaeso-Installation braucht.
order: 1
---

Kaeso läuft auf einem Linux-Server mit Docker. Bemessen Sie den Speicherplatz danach, wie viele Anfragen Sie protokollieren.

## Server

| Ressource | Mindestens |
| --- | --- |
| System | Linux mit Docker Engine und Docker Compose 2.24 oder neuer, auf `linux/amd64` oder `linux/arm64` |
| CPU | 2 vCPUs |
| Arbeitsspeicher | 4 GB. Am meisten nutzt ClickHouse, bis zu seiner Grenze `CLICKHOUSE_MEMORY` ([Container-Grenzen](configuration.md#container-grenzen)) |
| Speicherplatz | 20 GB, dazu Platz für Anfrageprotokolle |

[Der Updater](upgrades.md#der-updater) braucht außerdem Docker Engine 25 oder neuer.

## Arbeitsspeicher und Images

ClickHouse, das die Anfrageprotokolle speichert, braucht mehr Arbeitsspeicher als alle anderen Datenbanken zusammen. Gemessen am 31.10.2026 mit Docker 29.5.2, vor und nach einem Lauf des [Gateway-Benchmarks](../development/benchmark.md):

| Dienst | Arbeitsspeicher im Leerlauf | Arbeitsspeicher nach dem Benchmark | Image |
| --- | --- | --- | --- |
| ClickHouse | 193 MiB | 256 MiB | 981 MB |
| PostgreSQL | 75 MiB | 75 MiB | 672 MB |
| Valkey | 15 MiB | 15 MiB | — |
| Gateway | — | — | 117 bis 141 MB |

ClickHouse wurde am 16.11.2026 erneut gemessen, im Leerlauf und 5 Minuten nach Baseline, Agenten-Sitzung und 1.000 Streams des Benchmarks. Von seinen eigenen Diagnosetabellen schreibt es nur das Abfrageprotokoll, das es eine Woche aufbewahrt, und das Fehlerprotokoll, das es einen Monat aufbewahrt; Kaeso liest keine davon. Vorher ergab derselbe Lauf 461 MiB und 697 MiB. Eine Installation aus einem früheren Release behält die Diagnosetabellen, die sie schon geschrieben hat; sie wachsen nicht mehr.

Mit [ausgeschalteten Anfrageprotokollen](installation.md#festlegen-wie-anfrageprotokolle-gespeichert-werden) betreibt die Installation kein ClickHouse. Das spart im Leerlauf etwa 0,2 GB Arbeitsspeicher, nach Last 0,25 GB, und das Image mit 981 MB. Nutzung, Limits und Budgets funktionieren in beiden Fällen gleich.

## Netzwerk

Die Installation braucht eine Domain, deren DNS-Eintrag auf den Server zeigt, und diese Verbindungen:

| Richtung | Ports oder Hosts | Wofür |
| --- | --- | --- |
| Eingehend | TCP-Ports 80 und 443, dazu UDP-Port 443 für HTTP/3 | Das Zertifikat und HTTPS |
| Ausgehend | Der Host jedes Anbieters, den Sie nutzen ([Unterstützte Anbieter](../concepts/supported-providers.md)), oder die Basis-URL, die Sie für ihn festlegen ([Anbietereinstellungen](configuration.md#anbietereinstellungen)) | Die Anbieter, die Sie nutzen |
| Ausgehend | `oauth2.googleapis.com` | Zugriffstoken für Dienstkonto-Schlüssel von Gemini Enterprise Agent Platform |
| Ausgehend | `dashscope-*.aliyuncs.com` | Bilder, `qwen3-tts-flash`-Audio und Wan-Videos von QwenCloud, die QwenCloud mit Links beantwortet ([Images API](../api/images.md#anbieter)) |
| Ausgehend | Die Hosts, auf denen Anbieter fertige Videos ablegen, wie ihre Referenzen sie zeigen: `vidgen.x.ai` für SpaceX, `video-product.cdn.minimax.io` und OSS-Buckets von Alibaba Cloud wie `public-cdn-video-data-algeng.oss-cn-wulanchabu.aliyuncs.com` für MiniMax, `aigc-files.bigmodel.cn` für Z.ai. ElevenLabs nennt keinen festen Host; OpenRouter und Together AI liefern Dateien von ihren eigenen Hosts, Veo und Gemini Omni in ihrer Antwort | Fertige Videos herunterladen ([Videos API](../api/videos.md#ein-video-herunterladen)) |
| Ausgehend | `kpmr.kaeso.app` | Modelldaten von [KPMR](../kpmr/index.md), so oft auf Änderungen geprüft, wie KPMR es sagt, etwa jede Minute ([wie oft](../kpmr/sync.md#wie-oft-das-gateway-fragt)) |
| Ausgehend | `update.kaeso.app` | Die Suche nach neuen Kaeso-Releases, alle 5 Minuten; der anonyme [Nutzungsbericht](usage-report.md), einmal am Tag, wenn ein Instanz-Admin zustimmt; [Feedback](feedback.md), das Personen aus der Konsole senden; [Ankündigungen](announcements.md) von Kaeso, nach einer Release-Suche |
| Ausgehend | `www.ecb.europa.eu` | Die Referenzkurse der EZB für [Währungen](../concepts/currencies.md), alle 6 Stunden ([Wechselkurse](configuration.md#wechselkurse)) |
| Ausgehend | `acme-v02.api.letsencrypt.org`, `acme.zerossl.com` | Caddy, um das Zertifikat zu holen und zu erneuern |
| Ausgehend | `ghcr.io`, `pkg-containers.githubusercontent.com` | Docker, um die Images von Kaeso zu laden, wenn Sie installieren oder aktualisieren |
| Ausgehend | `registry-1.docker.io`, `auth.docker.io`, `production.cloudflare.docker.com` | Docker, um die Images von PostgreSQL, ClickHouse, Valkey und dem Socket-Proxy des Updaters zu laden |
| Ausgehend | `github.com`, `release-assets.githubusercontent.com` | Der Download von `compose.yaml` und `release.json` eines Releases, von Hand oder durch den Updater |
| Ausgehend | `api.github.com` | Der Updater und `gh attestation verify`, um die Attestierungen eines Releases zu holen |
| Ausgehend | `tmaproduction.blob.core.windows.net` | Der Updater und `gh attestation verify`, um den Inhalt der Attestierungen zu holen, den GitHub dort aufbewahrt. `gh` braucht den Host. Solange eine Firewall den Host sperrt, fragt der Updater stattdessen für jede ein weiteres Mal bei `api.github.com` nach, was GitHub bis zum 10. März 2028 zulässt |
| Ausgehend | Ihr SMTP-Server | Anmeldelinks, Einladungen, Warnungen und Sicherheitshinweise ([E-Mail](email.md)) |
| Ausgehend | Die Identitätsanbieter Ihrer Organisationen | Single Sign-on, wenn eine Organisation einen verbindet ([Anmeldung](sign-in.md)) |
| Ausgehend | Die Basis-URLs der eigenen Anbieter Ihrer Organisationen | Ihre Anfragen, direkt und nie über einen Proxy ([Eigene Anbieter](configuration.md#eigene-anbieter)) |
| Ausgehend | Die Adressen der MCP-Server, die Ihre Organisationen hinzufügen, über HTTPS | Ihre Tools, samt Anmelde- und Metadatenanfragen; ein privates Netzwerk nur, wenn `mcp_servers.allowed_networks` es nennt ([MCP-Server](configuration.md#mcp-server)) |
| Ausgehend | Die Adressen der Webhooks und Guardrails, die Ihre Organisationen hinzufügen | Zustellungen und Prüfungen; ein privates Netzwerk nur, wenn `webhooks.allowed_networks` oder `guardrails.allowed_networks` es nennt ([Webhooks](configuration.md#webhooks), [Guardrails](configuration.md#guardrails)) |
| Ausgehend | Ihr Trace-Collector, wenn `otel.endpoint` gesetzt ist | Traces von Anfragen und Tool-Aufrufen ([Traces](monitoring.md#traces)) |

Ohne Internetzugang arbeitet Kaeso mit den Modelldaten, die im Release enthalten sind, und Sie aktualisieren von Hand. Schalten Sie die ausgehenden Abfragen ab, wie [Installationen ohne Internetzugang](upgrades.md#installationen-ohne-internetzugang) zeigt.

## Speicherplatz für Anfrageprotokolle

Anfrageprotokolle liegen in ClickHouse und belegen keinen Speicherplatz, wenn sie ausgeschaltet sind. Planen Sie je Million Anfragen so viel Speicherplatz ein:

| Protokollierung | Je Million Anfragen |
| --- | --- |
| Nur Metadaten: Modell, Status, Token, Kosten und Zeiten | Etwa 0,1 GB |
| Metadaten und Inhalte, bei etwa 2,5 KB Text je Anfrage | Etwa 0,65 GB |

Die Inhalte wachsen mit der Länge Ihrer Prompts und Antworten. Die Aufbewahrung begrenzt die Gesamtmenge. Bei einer Million Anfragen am Tag belegen die Standardfristen etwa 9 GB Metadaten (90 Tage) und 16 GB Inhalte (30 Tage).

Ein Coding-Agent sendet mit jeder Runde sein ganzes Gespräch erneut, sodass die Anfragen einer Sitzung fast gleich sind. Kaeso speichert jede lange Nachricht, jeden System-Prompt und jedes Tool einer Anfrage im Format Anthropic Messages, OpenAI Chat Completions, OpenAI Responses oder Gemini einmal je Projekt, und ein Body nennt sie, statt sie zu wiederholen. So wächst der Inhalt einer Sitzung mit der Zahl ihrer Runden statt mit deren Quadrat. In einer Testsitzung mit 80 Runden belegten 2,5 MB Anfragen 42 KB auf dem Datenträger, ihre ersten 40 Runden die Hälfte davon.

Jede Organisation wählt ihre Aufbewahrung auf ihrer Seite **Protokollierung**, innerhalb der Höchstwerte der Instanz ([Anfrageprotokolle](../console/request-logs.md)). Die Seite **System** der Instanz zeigt, wie viel Platz die Protokolle belegen.

## Speicherplatz für PostgreSQL

PostgreSQL behält Nutzung und Audit-Logs dauerhaft, und sie belegen den größten Teil seines Speicherplatzes. Die Tabellen wachsen mit der Zahl der verwendeten Schlüssel und Modelle, nicht mit der Zahl der Anfragen:

| Aufbewahrt | Kommt hinzu | Speicherplatz mit Indizes |
| --- | --- | --- |
| Nutzung nach Tagen, dauerhaft | Eine Zeile je Schlüssel, Modell und Tag | Etwa 0,6 GB je Million Zeilen |
| Nutzung nach Viertelstunden, 95 Tage lang | Eine Zeile je Schlüssel, Modell und Viertelstunde mit Anfragen | Etwa 0,4 GB je Million Zeilen |
| Audit-Log, dauerhaft | Eine Zeile je Änderung | Etwa 0,4 GB je Million Zeilen |

Eine Installation, in der 200 Schlüssel je 2 Modelle 8 Stunden am Tag nutzen, erhält im Jahr etwa 150.000 Zeilen Nutzung nach Tagen, 0,1 GB, und hält 1,2 Millionen Zeilen nach Viertelstunden, 0,4 GB. Mit 3 Millionen Zeilen Nutzung nach Tagen und 2 Millionen Audit-Ereignissen brauchte die Nutzung eines ganzen Jahres in der Konsole 1 bis 2 Sekunden und eine Seite des Audit-Logs wenige Millisekunden.

