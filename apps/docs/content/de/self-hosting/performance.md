---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.10.3 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso Kaeso 0.10.2 und 0.8.0. Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## Kapazität

Diese Zahlen stammen von 64 Clients gegen einen Mock, der sofort antwortet, jedes Gateway auf denselben zwei dedizierten Kernen. Derselbe Treiber schaffte direkt zum Mock etwa 24.500 Anfragen pro Sekunde, also lief jedes Gateway an seiner eigenen Grenze:

| Gateway | Anfragen/s | Latenz p50 / p99 | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.3 | 5.487 | 11,5 / 18,3 ms | 364 µs | 164 + 622 MB |
| Kaeso 0.10.3, Anfrageprotokolle an | 4.482 | 13,8 / 25,9 ms | 440 µs | 278 + 1.496 MB |
| LiteLLM Rust, main bei `a4a4cc5` | 695 | 90,4 / 160,7 ms | 2.863 µs | 126 MB |
| Bifrost 2.9.2 | 2.215 | 25,6 / 62,5 ms | 899 µs | 437 MB |
| Portkey 1.15.2 | 666 | 93,6 / 143,2 ms | 1.699 µs | 295 MB |
| LiteLLM Python 1.114.2 | 48 | 1.477,0 / 1.778,0 ms | 21.286 µs | 950 MB |

Die CPU pro Anfrage ist die des Gateways. Kaesos Speicher ist der des Gateways plus der seiner Datenbanken: PostgreSQL und Valkey, mit Anfrageprotokollen auch ClickHouse. Die anderen Gateways liefen ohne Datenbank. Der höchste Speicher ist der höchste Wert der drei Runden. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt die Spanne jeder Runde.

## Zusätzliche Latenz

Zusätzliche Latenz ist die Zeit einer Anfrage durch das Gateway minus die Zeit derselben Anfrage direkt zum Mock. Der Mock antwortet wie ein schneller Anbieter in etwa 21 ms. Jede Zelle zeigt p50 / p99:

| Gateway | 1 Client | 4 Clients | 16 Clients |
| --- | --- | --- | --- |
| Kaeso 0.10.3 | +0,76 / +1,53 ms | +0,51 / +1,47 ms | +0,52 / +1,58 ms |
| Kaeso 0.10.3, Anfrageprotokolle an | +0,73 / +2,31 ms | +0,62 / +2,26 ms | +0,54 / +1,74 ms |
| LiteLLM Rust, main bei `a4a4cc5` | +2,37 / +2,98 ms | +4,20 / +7,49 ms | +6,2 / +16,4 ms |
| Bifrost 2.9.2 | +1,14 / +1,54 ms | +0,77 / +2,27 ms | +0,71 / +3,95 ms |
| Portkey 1.15.2 | +1,99 / +5,69 ms | +1,33 / +7,37 ms | +4,3 / +24,6 ms |
| LiteLLM Python 1.114.2 | +21,2 / +24,8 ms | +60,5 / +76,3 ms | +311 / +353 ms |

Eine Zeile für 64 Clients fehlt. Bei dieser Last teilen sich Mock und Treiber zwei Kerne und kommen nicht über etwa 2.900 Anfragen pro Sekunde. Den direkten Lauf abzuziehen, würde dann die Zeit jedes Gateways zu klein ausweisen; diese Last misst stattdessen die Kapazitätstabelle.

## Streams und Agent-Sitzungen

Der Streaming-Lauf sendet 200 gestreamte Anfragen bei 16 Clients. Die Sitzungsläufe spielen eine aufgezeichnete Claude-Code-Sitzung und eine aufgezeichnete Codex-Sitzung ab, je 30 Turns. Die zusätzliche Zeit einer Sitzung ist ihre Gesamtzeit durch das Gateway minus direkt zum Mock:

| Gateway | Zusätzliche Zeit bis zum ersten Token | Chunk-Abstand p99 | Claude-Code-Sitzung | Codex-Sitzung |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.3 | +1,09 ms | 8,7 ms | +49,3 ms | +57,6 ms |
| Kaeso 0.10.3, Anfrageprotokolle an | +1,39 ms | 9,0 ms | +53,9 ms | +82,3 ms |
| LiteLLM Rust, main bei `a4a4cc5` | +2,15 ms | 39,9 ms | +88,0 ms | +103,7 ms |
| Bifrost 2.9.2 | +2,00 ms | 8,5 ms | +145,2 ms | +105,0 ms |
| Portkey 1.15.2 | +28,01 ms | 9,3 ms | +118,8 ms | +115,8 ms |
| LiteLLM Python 1.114.2 | +381,93 ms | 61,4 ms | +713,5 ms | +680,3 ms |

Direkt zum Mock liegt der Chunk-Abstand bei 7,9 ms im p99. Jede gestreamte Sitzung lieferte durch jedes Gateway gültige Tool-Aufrufe.

## Wo andere Gateways vorn liegen

- **Speicher:** LiteLLM Rust kam über den ganzen Benchmark nie über 127 MB und braucht keine Datenbank. Kaeso erreichte über den ganzen Benchmark 164 MB, und seine PostgreSQL und Valkey belegten weitere 622 MB.
- **Anfrageprotokolle:** Mit jeder Anfrage in ClickHouse schaffte Kaeso 18 % weniger Anfragen pro Sekunde, und seine Datenbanken belegten 1.496 MB.

## 0.10.3 neben 0.10.2 und 0.8.0 auf einer Maschine

Kaeso 0.8.0, 0.10.2 und 0.10.3 liefen in diesem Lauf jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. So vergleichen sich die Versionen Zahl für Zahl, ohne die Maschine oder die Stunde dazwischen. Ein Schritt zählt nur, wo sich die Runden zweier Versionen nicht überschneiden:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.3 | 5.487 | 4.482 | +0,76 / +0,51 / +0,52 ms | +1,58 ms | 364 µs | 164 + 622 MB |
| Kaeso 0.10.2 | 5.290 | 4.403 | +0,75 / +0,57 / +0,57 ms | +1,62 ms | 376 µs | 146 + 570 MB |
| Kaeso 0.8.0 | 5.519 | 4.457 | +0,76 / +0,56 / +0,59 ms | +1,59 ms | 361 µs | 136 + 617 MB |

- **0.10.2 zu 0.10.3:** Der höchste Speicher der Datenbanken von 0.10.3 unter Volllast lag in jeder Runde höher, im Median 588 gegen 569 MB. Mit Anfrageprotokollen galt das auch für das Gateway selbst, 240 gegen 146 MB; 0.10.2 erreichte in seinem eigenen Lauf 239 MB.
- **0.8.0 zu 0.10.2:** 4 % weniger Anfragen pro Sekunde, 5.290 gegen 5.519, mit 4 % mehr CPU pro Anfrage, 376 gegen 361 µs. Mit Anfrageprotokollen lag der höchste Speicher des Gateways niedriger, 146 gegen 225 MB.
- **Überall sonst** in dieser Tabelle überschneiden sich die Runden, auch bei den Anfragen pro Sekunde mit und ohne Anfrageprotokolle; die Runden zeigen also keine Änderung der Anfragen pro Sekunde von 0.10.3 gegenüber beiden.

Die Runden zeigen nicht die Ursache einer Änderung. Die früheren Läufe, [0.10.2](https://kaeso.app/de/benchmarks/0.10.2), [0.8.0](https://kaeso.app/de/benchmarks/0.8.0), [0.7.9](https://kaeso.app/de/benchmarks/0.7.9), [0.7.5](https://kaeso.app/de/benchmarks/0.7.5), [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0), liefen auf anderen Maschinen desselben Typs und bleiben mit ihren Skripten und Rohdaten veröffentlicht. Kaesos eigener Benchmark misst jedes Release gegen das vorige; seine Berichte stehen in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

## Was jedes Gateway tat

Jedes Gateway lief so, wie sein Projekt es ausliefert, gegen den Mock im Format Anthropic Messages:

| Gateway | Bei jeder Anfrage geprüft | Gespeichert |
| --- | --- | --- |
| Kaeso 0.10.3 | Den [API-Schlüssel](../console/api-keys.md) eines Projekts und die Modelle, die das Projekt erlaubt | Nutzung in PostgreSQL; keine Anfrageprotokolle |
| Kaeso 0.10.3, Anfrageprotokolle an | Dasselbe | Nutzung in PostgreSQL und jede Anfrage in ClickHouse |
| LiteLLM Rust, `main` bei `a4a4cc5`, unveröffentlicht | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| LiteLLM Python 1.114.2 | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| Bifrost 2.9.2 | Keinen Schlüssel | Nichts; Logging und Stores aus |
| Portkey 1.15.2 | Keinen Schlüssel | Nichts; Logging aus |

## Wie es lief

- **Maschine:** eine DigitalOcean CPU-Optimized c-4 mit 4 dedizierten vCPUs (Intel Xeon Platinum 8168, 2,7 GHz), 8 GB Speicher, Ubuntu 24.04 und Docker, in London, am 19. Dezember 2026. Vor dem Lauf wurden ihre geplanten Jobs, Paket-Updates, snapd und die Agents des Anbieters abgeschaltet, ebenso Transparent Huge Pages und das Auslagern. Ihr Xeon ist älter als der des 0.8.0-Laufs (Platinum 8358): Dasselbe Kaeso 0.8.0 schaffte hier 5.519 Anfragen pro Sekunde gegenüber 7.037 dort, etwa ein Fünftel weniger. Der Treiber schaffte direkt zum Mock etwa 24.500 gegenüber etwa 28.000; deshalb liegen die Zahlen jedes Gateways niedriger als in jenem Lauf.
- **Kerne:** Jedes Gateway lief in Docker im Host-Netzwerk, fest auf zwei Kernen. Mock, Lasttreiber und Kaesos Datenbanken liefen auf den anderen beiden.
- **Benchmark:** `BerriAI/ai-gateway-bench` bei `44365ca`, Mock-Anbieter und Treiber unverändert: `load-probe` für Anfragen, `run_http_bench.py` für Streams und `session_runner.py` für Sitzungen.
- **Mock-Anbieter:** das erste Token nach 20 ms, dann 40 Tokens im Abstand von 5 ms. Im Kapazitätslauf antwortet er sofort.
- **Last:** 1, 4, 16 und 64 Clients mit 1.000, 2.000, 4.000 und 16.000 Anfragen pro Runde.
- **Runden:** drei, die Gateways in jeder Runde neu zufällig geordnet. Jedes Gateway wurde direkt nach einem direkten Lauf derselben Form gemessen.
- **CPU und Speicher:** jeder Prozess im Container des Gateways, viermal pro Sekunde gelesen, und ebenso seine Datenbanken.

Die Images liefen mit diesen Digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.3@sha256:9b2d7a43c0ec89f8ee2c7861669be4f17a41527f617e89e836dabf5082f1c83c
ghcr.io/logicplanes/kaeso-gateway:0.10.2@sha256:accdc5f846221c19ba68ad192e2ed5d73f1d5560b432e861cab9bbddc1933624
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.2@sha256:bbd6a42197374609fba9da8ca2e4a48d96cae2c60662d94ecd4627fe3481bec3
maximhq/bifrost:v2.9.2@sha256:1d0a243bf1d1c3e52c4673e0b8a0fca937774c3172e46023d1b5865cde76352e
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust hat noch kein veröffentlichtes Image. Es wurde aus `BerriAI/litellm` bei `a4a4cc5`, dem neuesten Commit von `main`, als der Lauf festgelegt wurde, mit `rust:1.98.0` gebaut.

> [!IMPORTANT]
> Der Autor von Kaeso hat diesen Benchmark auf einer Maschine gemessen. BerriAI nennt seine eigenen veröffentlichten Ergebnisse Single-Host und vom Anbieter gemessen; das gilt hier genauso. Messen Sie selbst nach, bevor Sie sich darauf verlassen.

## Selbst messen

Nehmen Sie eine frische Ubuntu-24.04-Maschine mit vier Kernen und arbeiten Sie als root. Das Setup installiert Docker, baut den Benchmark und LiteLLM Rust bei denselben Commits und lädt jedes Image über seinen Digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.3/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Drei Runden aller Gateways dauern etwa anderthalb Stunden, der Kapazitätslauf weitere 15 Minuten. Die Ergebnisse landen in `/root/out` und `/root/cap`. Jede Kaeso-Version ist ein eigenes Gateway, `kaeso-0.10.3`, `kaeso-logs-0.10.3` und so weiter; nennen Sie Gateways nach `run.py`, um nur diese zu messen. Absolute Zahlen ändern sich von Maschine zu Maschine; vergleichen Sie Gateways aus demselben Lauf.

## Nächste Schritte

- [Anforderungen](requirements.md): Bemessen Sie den Server für den Verkehr, den Sie erwarten.
- [Mehrere Gateways](scaling.md): Betreiben Sie weitere Gateways, wenn eines nicht reicht.
- [Gateway-Benchmark](../development/benchmark.md): Messen Sie Kaeso allein mit Streams, Abbrüchen und langsamen Apps.
