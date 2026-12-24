---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.10.5 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso Kaeso 0.10.4, 0.10.3 und 0.8.0. Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden, außer in den 20-Runden-Tests der Kaeso-Versionen. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## 0.10.7 gegen 0.10.6

Die veröffentlichten Images von Kaeso 0.10.7, 0.10.6 und 0.8.0 liefen über 20 gepaarte Runden gegeneinander, auf einer anderen Maschine als der Rest dieser Seite. Ohne Anfrageprotokolle schafft 0.10.7 59 % mehr Anfragen pro Sekunde als 0.10.6 und braucht 37 % weniger CPU pro Anfrage. Dies sind die Mittelwerte ohne Anfrageprotokolle, jede Differenz mit ihrem 99-%-Intervall:

| Ohne Anfrageprotokolle | 0.10.6 | 0.10.7 | Differenz |
| --- | --- | --- | --- |
| Anfragen/s unter Volllast | 5.004 | 7.957 | +59,0 % (+48,3 bis +69,7) |
| CPU pro Anfrage unter Volllast | 401 µs | 252 µs | −37,2 % (−43,0 bis −31,3) |
| Höchster Speicher unter Volllast | 154 MB | 132 MB | −14,1 % (−25,4 bis −2,9) |
| Zusätzlich p50, 1 Client | 1,34 ms | 0,92 ms | −0,42 ms (−0,49 bis −0,35) |
| Zusätzlich p99, 16 Clients | 2,23 ms | 1,56 ms | −0,67 ms (−0,92 bis −0,41) |

Mit Anfrageprotokollen wurde eine der Reserveprüfungen verfehlt, die vor dem Lauf festgelegt waren. In 8 weiteren Runden mit nur der Hälfte der CPUs für die Last änderten sich die Anfragen pro Sekunde von 0.10.7 um −6,7 %, und die Grenze war 5 % ([was das bedeutet](https://kaeso.app/de/benchmarks/0.10.7#room)). Dieselben Mittelwerte mit Anfrageprotokollen:

| Mit Anfrageprotokollen | 0.10.6 | 0.10.7 | Differenz |
| --- | --- | --- | --- |
| Anfragen/s unter Volllast | 4.187 | 6.904 | +64,9 % (+53,0 bis +76,8) |
| CPU pro Anfrage unter Volllast | 477 µs | 291 µs | −39,0 % (−43,9 bis −34,1) |
| Höchster Speicher unter Volllast | 245 MB | 300 MB | +22,5 % (+5,1 bis +39,9) |
| Zusätzlich p50, 1 Client | 1,27 ms | 0,92 ms | −0,35 ms (−0,40 bis −0,30) |
| Zusätzlich p99, 16 Clients | 2,75 ms | 1,76 ms | −0,99 ms (−1,30 bis −0,68) |

- **Speicher:** Der höchste Speicher des Gateways sank ohne Anfrageprotokolle und stieg mit ihnen.
- **0.10.6 gegen 0.8.0:** kein Unterschied in diesem Lauf, bis auf einen um 12 % höheren Spitzenwert beim Speicher ohne Anfrageprotokolle. Im [früheren Test über 20 Runden](#0106-gegen-ältere-versionen-über-20-runden) auf einer anderen Maschine war 0.10.6 unter Volllast langsamer.
- **Maschine:** ein Basic-Droplet von DigitalOcean mit Premium-AMD-CPUs, 8 geteilten vCPUs und 16 GB Speicher, in New York am 23. Dezember 2026. Das Gateway hatte zwei der vCPUs.

Vergleichen Sie diese Zahlen nicht mit den anderen auf dieser Seite. Die Last hatte hier mehr CPUs als in früheren Läufen: sechs für ihre Teile und die Datenbanken statt zwei. [kaeso.app/benchmarks/0.10.7](https://kaeso.app/de/benchmarks/0.10.7) zeigt die Vergleiche, die Rohdaten und die Skripte.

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

Kaeso 0.8.0, 0.10.3, 0.10.4 und 0.10.5 liefen in diesem Lauf jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. So vergleichen sich die Versionen Zahl für Zahl, ohne die Maschine oder die Stunde dazwischen. Die Tabelle zeigt die Mediane aus drei Runden, beim Speicher die höchste Runde:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.5 | 5.506 | 4.550 | +0,61 / +0,52 / +0,53 ms | +1,44 ms | 361 µs | 122 + 562 MB |
| Kaeso 0.10.4 | 5.476 | 4.391 | +0,61 / +0,43 / +0,58 ms | +1,37 ms | 365 µs | 127 + 592 MB |
| Kaeso 0.10.3 | 5.420 | 4.591 | +0,61 / +0,46 / +0,63 ms | +1,44 ms | 367 µs | 148 + 616 MB |
| Kaeso 0.8.0 | 5.572 | 4.424 | +0,62 / +0,44 / +0,56 ms | +1,99 ms | 358 µs | 145 + 660 MB |

Drei Runden klären die großen Abstände zwischen Gateways, aber keine kleinen Schritte zwischen Versionen. Auch wenn sich nichts geändert hat, überschneiden sich die Runden in einem von zehn Vergleichen nicht. Deshalb maß ein gepaarter Test mit 20 Runden diese Versionen noch einmal, auf einer anderen c-4 mit einem Xeon Platinum 8280.

Dort zählt ein Unterschied nur, wo sein 99-%-Intervall die Null nicht enthält. „Grenzwertig“ heißt, dass es sie nur knapp ausschließt und ein etwas breiteres Intervall sie enthält:

- **0.10.4 zu 0.10.5:** Ohne Anfrageprotokolle 3,4 % mehr Anfragen pro Sekunde (+0,2 bis +5,9 %) und 3,3 % weniger CPU pro Anfrage unter Volllast (−6,0 bis −0,1 %, grenzwertig). Die drei Runden zeigten mit Anfrageprotokollen 4 % mehr Anfragen; das haben die 20 Runden nicht gemessen.
- **0.10.3 zu 0.10.4:** Ohne Anfrageprotokolle 3,3 % weniger Anfragen pro Sekunde (−6,6 bis −0,4 %, grenzwertig) und 3,4 % mehr CPU pro Anfrage unter Volllast (+0,5 bis +7,0 %, grenzwertig). Die drei Runden zeigten mit Anfrageprotokollen 4 % weniger Anfragen; das haben die 20 Runden nicht gemessen.
- **0.8.0 zu 0.10.3:** Die 20 Runden zeigen keinen Unterschied bei den Anfragen pro Sekunde, weder mit Anfrageprotokollen (−3,2 bis +2,1 %) noch ohne (−4,5 bis +2,6 %). Die drei Runden hatten mit ihnen 4 % mehr gezeigt. Mit Anfrageprotokollen liegt die CPU pro Anfrage bei 16 Clients 2,6 % höher (+0,9 bis +4,8 %). Die zusätzliche Latenz (p50) ist dann bei 1 Client 0,03 ms länger (+0,01 bis +0,05 ms, nicht geplant).
- **Zusätzliche Latenz (p50) bei 16 Clients, ohne Anfrageprotokolle:** Die Schritte in der Tabelle betragen höchstens 0,07 ms. Das ist selbst für 20 Runden zu klein, und sie wurden dort nicht gemessen.
- **Höchster Speicher des Gateways selbst, mit Anfrageprotokollen:** 0.10.5 erreichte im Median der drei Runden 273 MB, 0.8.0 220 MB. Diese beiden haben die 20 Runden nicht verglichen.

Die Runden zeigen nicht die Ursache einer Änderung.

### 0.10.6 gegen ältere Versionen über 20 Runden

Jede Zelle ist die mittlere Änderung von der älteren Version zu 0.10.6, mit ihrem 99-%-Intervall:

| Messgröße | Gegen 0.8.0, mit Anfrageprotokollen | Gegen 0.8.0, ohne Anfrageprotokolle | Gegen 0.10.3, mit Anfrageprotokollen |
| --- | --- | --- | --- |
| Anfragen/s unter Volllast | −7,1 % (−9,4 bis −5,1) | −5,6 % (−8,3 bis −4,0) | −6,4 % (−8,6 bis −4,0) |
| CPU pro Anfrage, 16 Clients | +7,2 % (+5,7 bis +8,7) | +5,7 % (+4,5 bis +7,8) | +4,4 % (+2,4 bis +5,9) |
| Höchster Speicher unter Volllast | +36 MB (+21 bis +59) | +25 MB (+15 bis +37) | +44 MB (+17 bis +75) |
| Zusätzlich p50, 1 Client | +0,05 ms (+0,03 bis +0,08) | +0,07 ms (+0,05 bis +0,09) | +0,02 ms (−0,004 bis +0,040) |
| Zusätzlich p50, 4 Clients | +0,05 ms (+0,02 bis +0,09) | +0,04 ms (−0,02 bis +0,10) | +0,02 ms (−0,02 bis +0,05) |
| Zusätzlich p50, 16 Clients | +0,05 ms (−0,04 bis +0,14) | +0,10 ms (+0,03 bis +0,17) | +0,06 ms (−0,02 bis +0,15) |
| Zusätzlich p99, 16 Clients | +0,15 ms (−0,10 bis +0,40) | +0,20 ms (−0,02 bis +0,48) | +0,07 ms (−0,35 bis +0,41) |

- **Volllast:** In diesem Test war 0.10.6 langsamer als 0.8.0 und mit Anfrageprotokollen auch langsamer als 0.10.3. In diesen Vergleichen brauchte es mehr CPU und Speicher.
- **Zusätzliche Latenz mit Anfrageprotokollen:** Bei 16 Clients zeigen die 20 Runden keinen Unterschied. Die drei Runden hatten 0.10.5 dort über 0.8.0 gezeigt: 0,59 gegen 0,43 ms (p50) und 2,25 gegen 1,59 ms (p99). Bei 1 und 4 Clients fügt 0.10.6 im p50 0,05 ms mehr hinzu als 0.8.0.
- **Zusätzliche Latenz ohne Anfrageprotokolle:** 0.10.6 fügt im p50 bei 16 Clients 0,10 ms mehr hinzu als 0.8.0, bei 1 Client 0,07 ms.
- **Zweiter Test mit 20 Runden, ohne Anfrageprotokolle:** 0.10.6 schaffte 3,4 % weniger Anfragen pro Sekunde als 0.8.0 (−7,4 bis +0,3 %) und 1,9 % weniger als 0.10.3 (−5,2 bis +1,6 %). Beide Intervalle enthalten die Null, die für CPU und Speicher ebenso.
- **Der Schritt von 0.10.5 zu 0.10.6 in diesem Test:** 1,8 % weniger Anfragen pro Sekunde, wobei das Intervall die Null enthält (−4,9 bis +0,1 %), und 1,8 % mehr CPU pro Anfrage unter Volllast (+0,1 bis +5,7 %, grenzwertig).

Die Zeilen für 1 und 4 Clients und die Vergleiche des zweiten Tests mit 0.8.0 und 0.10.3 kamen nachträglich hinzu und waren nicht geplant. Jeder Vergleich und seine Rohdaten stehen auf [kaeso.app/benchmarks/releases](https://kaeso.app/de/benchmarks/releases#paired).

### Frühere Läufe

Die früheren Läufe sind [0.10.4](https://kaeso.app/de/benchmarks/0.10.4), [0.10.3](https://kaeso.app/de/benchmarks/0.10.3), [0.10.2](https://kaeso.app/de/benchmarks/0.10.2), [0.8.0](https://kaeso.app/de/benchmarks/0.8.0), [0.7.9](https://kaeso.app/de/benchmarks/0.7.9), [0.7.5](https://kaeso.app/de/benchmarks/0.7.5), [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0). Sie liefen auf anderen Maschinen desselben Typs und bleiben mit ihren Skripten und Rohdaten veröffentlicht. Kaesos eigener Benchmark misst jedes Release gegen das vorige; seine Berichte stehen in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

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
