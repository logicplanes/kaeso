---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.10.5 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso Kaeso 0.10.4, 0.10.3 und 0.8.0. Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## Kapazität

Diese Zahlen stammen von 64 Clients gegen einen Mock, der sofort antwortet, jedes Gateway auf denselben zwei dedizierten Kernen. Derselbe Treiber schaffte direkt zum Mock etwa 24.600 Anfragen pro Sekunde, also lief jedes Gateway an seiner eigenen Grenze:

| Gateway | Anfragen/s | Latenz p50 / p99 | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.5 | 5.506 | 11,4 / 18,2 ms | 361 µs | 122 + 562 MB |
| Kaeso 0.10.5, Anfrageprotokolle an | 4.550 | 13,6 / 24,1 ms | 434 µs | 274 + 1.394 MB |
| LiteLLM Rust, main bei `caf565a` | 700 | 89,9 / 158,3 ms | 2.843 µs | 128 MB |
| Bifrost 2.9.2 | 2.223 | 25,4 / 62,3 ms | 895 µs | 435 MB |
| Portkey 1.15.2 | 681 | 89,4 / 140,5 ms | 1.674 µs | 299 MB |
| LiteLLM Python 1.114.2 | 52 | 1.345,6 / 1.735,6 ms | 19.437 µs | 952 MB |

Die CPU pro Anfrage ist die des Gateways. Kaesos Speicher ist der des Gateways plus der seiner Datenbanken: PostgreSQL und Valkey, mit Anfrageprotokollen auch ClickHouse. Die anderen Gateways liefen ohne Datenbank. Der höchste Speicher ist der höchste Wert der drei Runden. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt die Spanne jeder Runde.

## Zusätzliche Latenz

Zusätzliche Latenz ist die Zeit einer Anfrage durch das Gateway minus die Zeit derselben Anfrage direkt zum Mock. Der Mock antwortet wie ein schneller Anbieter in etwa 22 ms. Jede Zelle zeigt p50 / p99:

| Gateway | 1 Client | 4 Clients | 16 Clients |
| --- | --- | --- | --- |
| Kaeso 0.10.5 | +0,61 / +1,34 ms | +0,52 / +1,20 ms | +0,53 / +1,44 ms |
| Kaeso 0.10.5, Anfrageprotokolle an | +0,68 / +1,74 ms | +0,53 / +1,46 ms | +0,59 / +2,25 ms |
| LiteLLM Rust, main bei `caf565a` | +2,13 / +2,78 ms | +4,12 / +7,89 ms | +6,3 / +16,6 ms |
| Bifrost 2.9.2 | +1,04 / +1,42 ms | +0,90 / +2,34 ms | +0,71 / +3,79 ms |
| Portkey 1.15.2 | +1,85 / +5,15 ms | +1,32 / +8,06 ms | +4,2 / +25,5 ms |
| LiteLLM Python 1.114.2 | +19,3 / +23,8 ms | +53,0 / +64,6 ms | +280 / +324 ms |

Eine Zeile für 64 Clients fehlt. Bei dieser Last teilen sich Mock und Treiber zwei Kerne und kommen nicht über etwa 2.900 Anfragen pro Sekunde. Den direkten Lauf abzuziehen, würde dann die Zeit jedes Gateways zu klein ausweisen; diese Last misst stattdessen die Kapazitätstabelle.

## Streams und Agent-Sitzungen

Der Streaming-Lauf sendet 200 gestreamte Anfragen bei 16 Clients. Die Sitzungsläufe spielen eine aufgezeichnete Claude-Code-Sitzung und eine aufgezeichnete Codex-Sitzung ab, je 30 Turns. Die zusätzliche Zeit einer Sitzung ist ihre Gesamtzeit durch das Gateway minus direkt zum Mock:

| Gateway | Zusätzliche Zeit bis zum ersten Token | Chunk-Abstand p99 | Claude-Code-Sitzung | Codex-Sitzung |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.5 | +1,05 ms | 8,3 ms | +48,8 ms | +58,5 ms |
| Kaeso 0.10.5, Anfrageprotokolle an | +1,46 ms | 8,8 ms | +53,1 ms | +61,3 ms |
| LiteLLM Rust, main bei `caf565a` | +1,65 ms | 39,9 ms | +93,0 ms | +110,5 ms |
| Bifrost 2.9.2 | +1,88 ms | 8,5 ms | +141,8 ms | +115,6 ms |
| Portkey 1.15.2 | +27,73 ms | 9,7 ms | +110,6 ms | +114,6 ms |
| LiteLLM Python 1.114.2 | +358,82 ms | 61,0 ms | +668,8 ms | +648,0 ms |

Direkt zum Mock liegt der Chunk-Abstand bei 8,1 ms im p99. Jede gestreamte Sitzung lieferte durch jedes Gateway gültige Tool-Aufrufe.

## Wo andere Gateways vorn liegen

- **Speicher:** LiteLLM Rust blieb über den ganzen Benchmark unter 130 MB und braucht keine Datenbank. Bifrost erreichte 435 MB und Portkey 299 MB, ebenfalls ohne Datenbank. Kaeso erreichte ohne Anfrageprotokolle 155 MB und mit ihnen 274 MB. Seine PostgreSQL und Valkey belegten unter Volllast weitere 562 MB.
- **Anfrageprotokolle:** Mit jeder Anfrage in ClickHouse schaffte Kaeso 17 % weniger Anfragen pro Sekunde, und seine Datenbanken belegten 1.394 MB. Kaeso braucht dann mehr Speicher als jedes andere Gateway hier.
- **Eine Anfrage nach der anderen:** Mit einem Client fügte Bifrost im p99 weniger hinzu als Kaeso mit Anfrageprotokollen, 1,42 gegen 1,74 ms.

## 0.10.5 neben 0.10.4, 0.10.3 und 0.8.0 auf einer Maschine

Kaeso 0.8.0, 0.10.3, 0.10.4 und 0.10.5 liefen in diesem Lauf jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. So vergleichen sich die Versionen Zahl für Zahl, ohne die Maschine oder die Stunde dazwischen. Ein Schritt zählt nur, wo sich die Runden zweier Versionen nicht überschneiden:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.5 | 5.506 | 4.550 | +0,61 / +0,52 / +0,53 ms | +1,44 ms | 361 µs | 122 + 562 MB |
| Kaeso 0.10.4 | 5.476 | 4.391 | +0,61 / +0,43 / +0,58 ms | +1,37 ms | 365 µs | 127 + 592 MB |
| Kaeso 0.10.3 | 5.420 | 4.591 | +0,61 / +0,46 / +0,63 ms | +1,44 ms | 367 µs | 148 + 616 MB |
| Kaeso 0.8.0 | 5.572 | 4.424 | +0,62 / +0,44 / +0,56 ms | +1,99 ms | 358 µs | 145 + 660 MB |

- **0.10.4 zu 0.10.5:** Mit Anfrageprotokollen 4 % mehr Anfragen pro Sekunde, im Median 4.550 gegen 4.391. Die Runden von 0.10.5 überschneiden sich mit denen von 0.10.3 und 0.8.0.
- **0.10.3 zu 0.10.4:** Mit Anfrageprotokollen 4 % weniger Anfragen pro Sekunde, im Median 4.391 gegen 4.591. Ohne Anfrageprotokolle lag die zusätzliche Latenz (p50) bei 16 Clients niedriger, +0,58 gegen +0,63 ms.
- **0.8.0 zu 0.10.3:** Mit Anfrageprotokollen 4 % mehr Anfragen pro Sekunde, im Median 4.591 gegen 4.424. Ohne Anfrageprotokolle lag die zusätzliche Latenz (p50) bei 16 Clients höher, +0,63 gegen +0,56 ms.
- **Mit Anfrageprotokollen schlechter als 0.8.0:** Bei 16 Clients lag die zusätzliche Latenz von 0.10.5 bei 0,59 ms (p50) und 2,25 ms (p99), die von 0.8.0 bei 0,43 und 1,59 ms. Der höchste Speicher des Gateways selbst unter Volllast lag im Median bei 273 gegen 220 MB. Keine dieser Runden überschneidet sich mit denen von 0.8.0. Dieser Speicher lag auch jenseits der Runden über den 246 MB von 0.10.3.
- **Überall sonst** in dieser Tabelle überschneiden sich die Runden jeder Version mit denen der nächsten, auch bei den Anfragen pro Sekunde ohne Anfrageprotokolle. Ohne Anfrageprotokolle zeigen die Runden also keine Änderung der Anfragen pro Sekunde zwischen den vier Versionen.

Die Runden zeigen nicht die Ursache einer Änderung. Die früheren Läufe sind [0.10.4](https://kaeso.app/de/benchmarks/0.10.4), [0.10.3](https://kaeso.app/de/benchmarks/0.10.3), [0.10.2](https://kaeso.app/de/benchmarks/0.10.2), [0.8.0](https://kaeso.app/de/benchmarks/0.8.0), [0.7.9](https://kaeso.app/de/benchmarks/0.7.9), [0.7.5](https://kaeso.app/de/benchmarks/0.7.5), [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0). Sie liefen auf anderen Maschinen desselben Typs und bleiben mit ihren Skripten und Rohdaten veröffentlicht. Kaesos eigener Benchmark misst jedes Release gegen das vorige; seine Berichte stehen in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

## Was jedes Gateway tat

Jedes Gateway lief so, wie sein Projekt es ausliefert, gegen den Mock im Format Anthropic Messages:

| Gateway | Bei jeder Anfrage geprüft | Gespeichert |
| --- | --- | --- |
| Kaeso 0.10.5 | Den [API-Schlüssel](../console/api-keys.md) eines Projekts und die Modelle, die das Projekt erlaubt | Nutzung in PostgreSQL; keine Anfrageprotokolle |
| Kaeso 0.10.5, Anfrageprotokolle an | Dasselbe | Nutzung in PostgreSQL und jede Anfrage in ClickHouse |
| LiteLLM Rust, `main` bei `caf565a`, unveröffentlicht | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| LiteLLM Python 1.114.2 | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| Bifrost 2.9.2 | Keinen Schlüssel | Nichts; Logging und Stores aus |
| Portkey 1.15.2 | Keinen Schlüssel | Nichts; Logging aus |

## Wie es lief

- **Maschine:** eine DigitalOcean CPU-Optimized c-4 mit 4 dedizierten vCPUs (Intel Xeon Platinum 8168, 2,7 GHz), 8 GB Speicher, Ubuntu 24.04 und Docker, in London, am 22. Dezember 2026. Vor dem Lauf wurden ihre geplanten Jobs, Paket-Updates, snapd und die Agents des Anbieters abgeschaltet, ebenso Transparent Huge Pages und das Auslagern. Ihr Xeon ist das Modell des 0.10.3-Laufs, nicht das des 0.10.4-Laufs (Platinum 8280), und älter als der des 0.8.0-Laufs (Platinum 8358). Dasselbe Kaeso 0.8.0 schaffte hier 5.572 Anfragen pro Sekunde gegenüber 7.037 im 0.8.0-Lauf, 21 % weniger. Der Treiber schaffte direkt zum Mock etwa 24.600 gegenüber etwa 28.000, und jedes Gateway schaffte weniger Anfragen pro Sekunde als in jenem Lauf.
- **Kerne:** Jedes Gateway lief in Docker im Host-Netzwerk, fest auf zwei Kernen. Mock, Lasttreiber und Kaesos Datenbanken liefen auf den anderen beiden.
- **Benchmark:** `BerriAI/ai-gateway-bench` bei `44365ca`, Mock-Anbieter und Treiber unverändert: `load-probe` für Anfragen, `run_http_bench.py` für Streams und `session_runner.py` für Sitzungen.
- **Mock-Anbieter:** das erste Token nach 20 ms, dann 40 Tokens im Abstand von 5 ms. Im Kapazitätslauf antwortet er sofort.
- **Last:** 1, 4, 16 und 64 Clients mit 1.000, 2.000, 4.000 und 16.000 Anfragen pro Runde.
- **Runden:** drei, die Gateways in jeder Runde neu zufällig geordnet. Jedes Gateway wurde direkt nach einem direkten Lauf derselben Form gemessen.
- **CPU und Speicher:** jeder Prozess im Container des Gateways, viermal pro Sekunde gelesen, und ebenso seine Datenbanken.

Die Images liefen mit diesen Digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.5@sha256:e6675a2bf4be4a590524be3c9efdaa4b19ec06ac0122dfe023c30e06fed8d3c6
ghcr.io/logicplanes/kaeso-gateway:0.10.4@sha256:f64b005259ea96044871339cf51fb6153acc83d0cf332490cac361e76539b017
ghcr.io/logicplanes/kaeso-gateway:0.10.3@sha256:9b2d7a43c0ec89f8ee2c7861669be4f17a41527f617e89e836dabf5082f1c83c
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.2@sha256:bbd6a42197374609fba9da8ca2e4a48d96cae2c60662d94ecd4627fe3481bec3
maximhq/bifrost:v2.9.2@sha256:1d0a243bf1d1c3e52c4673e0b8a0fca937774c3172e46023d1b5865cde76352e
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust hat noch kein veröffentlichtes Image. Es wurde aus `BerriAI/litellm` bei `caf565a`, dem neuesten Commit von `main`, als der Lauf festgelegt wurde, mit `rust:1.98.0` gebaut. Es schaffte hier 700 Anfragen pro Sekunde. Im 0.10.4-Lauf schaffte `c88f817` 1.061 auf einem anderen Prozessor. Im 0.10.3-Lauf schaffte `a4a4cc5` 695 auf diesem Prozessormodell.

> [!IMPORTANT]
> Der Autor von Kaeso hat diesen Benchmark auf einer Maschine gemessen. BerriAI nennt seine eigenen veröffentlichten Ergebnisse Single-Host und vom Anbieter gemessen; das gilt hier genauso. Messen Sie selbst nach, bevor Sie sich darauf verlassen.

## Selbst messen

Nehmen Sie eine frische Ubuntu-24.04-Maschine mit vier Kernen und arbeiten Sie als root. Das Setup installiert Docker, baut den Benchmark und LiteLLM Rust bei denselben Commits und lädt jedes Image über seinen Digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.5/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Drei Runden aller Gateways dauern etwa zwei Stunden, der Kapazitätslauf weitere 20 Minuten. Die Ergebnisse landen in `/root/out` und `/root/cap`. Jede Kaeso-Version ist ein eigenes Gateway, `kaeso-0.10.5`, `kaeso-logs-0.10.5` und so weiter; nennen Sie Gateways nach `run.py`, um nur diese zu messen. Absolute Zahlen ändern sich von Maschine zu Maschine; vergleichen Sie Gateways aus demselben Lauf.

## Nächste Schritte

- [Anforderungen](requirements.md): Bemessen Sie den Server für den Verkehr, den Sie erwarten.
- [Mehrere Gateways](scaling.md): Betreiben Sie weitere Gateways, wenn eines nicht reicht.
- [Gateway-Benchmark](../development/benchmark.md): Messen Sie Kaeso allein mit Streams, Abbrüchen und langsamen Apps.
