---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.10.4 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso Kaeso 0.10.3 und 0.8.0. Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## Kapazität

Diese Zahlen stammen von 64 Clients gegen einen Mock, der sofort antwortet, jedes Gateway auf denselben zwei dedizierten Kernen. Derselbe Treiber schaffte direkt zum Mock etwa 26.900 Anfragen pro Sekunde, also lief jedes Gateway an seiner eigenen Grenze:

| Gateway | Anfragen/s | Latenz p50 / p99 | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | 5.660 | 11,1 / 17,8 ms | 351 µs | 153 + 603 MB |
| Kaeso 0.10.4, Anfrageprotokolle an | 4.684 | 13,3 / 24,1 ms | 424 µs | 267 + 1.566 MB |
| LiteLLM Rust, main bei `c88f817` | 1.061 | 59,7 / 101,0 ms | 1.873 µs | 127 MB |
| Bifrost 2.9.2 | 2.512 | 22,2 / 57,1 ms | 793 µs | 450 MB |
| Portkey 1.15.2 | 705 | 88,3 / 129,2 ms | 1.608 µs | 300 MB |
| LiteLLM Python 1.114.2 | 53 | 1.335,2 / 1.769,0 ms | 19.073 µs | 950 MB |

Die CPU pro Anfrage ist die des Gateways. Kaesos Speicher ist der des Gateways plus der seiner Datenbanken: PostgreSQL und Valkey, mit Anfrageprotokollen auch ClickHouse. Die anderen Gateways liefen ohne Datenbank. Der höchste Speicher ist der höchste Wert der drei Runden. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt die Spanne jeder Runde.

## Zusätzliche Latenz

Zusätzliche Latenz ist die Zeit einer Anfrage durch das Gateway minus die Zeit derselben Anfrage direkt zum Mock. Der Mock antwortet wie ein schneller Anbieter in etwa 22 ms. Jede Zelle zeigt p50 / p99:

| Gateway | 1 Client | 4 Clients | 16 Clients |
| --- | --- | --- | --- |
| Kaeso 0.10.4 | +0,85 / +1,18 ms | +0,60 / +1,25 ms | +0,57 / +1,37 ms |
| Kaeso 0.10.4, Anfrageprotokolle an | +0,83 / +1,93 ms | +0,65 / +2,04 ms | +0,67 / +2,02 ms |
| LiteLLM Rust, main bei `c88f817` | +2,09 / +2,44 ms | +3,36 / +6,14 ms | +2,97 / +8,38 ms |
| Bifrost 2.9.2 | +1,20 / +1,46 ms | +0,88 / +2,29 ms | +0,52 / +2,64 ms |
| Portkey 1.15.2 | +2,05 / +5,18 ms | +1,27 / +7,62 ms | +4,0 / +20,9 ms |
| LiteLLM Python 1.114.2 | +20,6 / +22,7 ms | +52,6 / +64,0 ms | +273 / +311 ms |

Eine Zeile für 64 Clients fehlt. Bei dieser Last teilen sich Mock und Treiber zwei Kerne und kommen nicht über etwa 2.900 Anfragen pro Sekunde. Den direkten Lauf abzuziehen, würde dann die Zeit jedes Gateways zu klein ausweisen; diese Last misst stattdessen die Kapazitätstabelle.

## Streams und Agent-Sitzungen

Der Streaming-Lauf sendet 200 gestreamte Anfragen bei 16 Clients. Die Sitzungsläufe spielen eine aufgezeichnete Claude-Code-Sitzung und eine aufgezeichnete Codex-Sitzung ab, je 30 Turns. Die zusätzliche Zeit einer Sitzung ist ihre Gesamtzeit durch das Gateway minus direkt zum Mock:

| Gateway | Zusätzliche Zeit bis zum ersten Token | Chunk-Abstand p99 | Claude-Code-Sitzung | Codex-Sitzung |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | +1,02 ms | 7,9 ms | +46,3 ms | +53,6 ms |
| Kaeso 0.10.4, Anfrageprotokolle an | +1,24 ms | 8,4 ms | +52,4 ms | +64,1 ms |
| LiteLLM Rust, main bei `c88f817` | +1,68 ms | 40,2 ms | +90,1 ms | +95,7 ms |
| Bifrost 2.9.2 | +1,64 ms | 8,0 ms | +149,2 ms | +93,6 ms |
| Portkey 1.15.2 | +27,68 ms | 8,7 ms | +118,9 ms | +115,5 ms |
| LiteLLM Python 1.114.2 | +297,46 ms | 54,1 ms | +660,5 ms | +698,5 ms |

Direkt zum Mock liegt der Chunk-Abstand bei 7,8 ms im p99. Jede gestreamte Sitzung lieferte durch jedes Gateway gültige Tool-Aufrufe.

## Wo andere Gateways vorn liegen

- **Speicher:** LiteLLM Rust kam über den ganzen Benchmark nie über 127 MB und braucht keine Datenbank. Kaeso erreichte über den ganzen Benchmark 156 MB, und seine PostgreSQL und Valkey belegten weitere 603 MB.
- **Anfrageprotokolle:** Mit jeder Anfrage in ClickHouse schaffte Kaeso 17 % weniger Anfragen pro Sekunde, und seine Datenbanken belegten 1.566 MB.

## 0.10.4 neben 0.10.3 und 0.8.0 auf einer Maschine

Kaeso 0.8.0, 0.10.3 und 0.10.4 liefen in diesem Lauf jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. So vergleichen sich die Versionen Zahl für Zahl, ohne die Maschine oder die Stunde dazwischen. Ein Schritt zählt nur, wo sich die Runden zweier Versionen nicht überschneiden:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.4 | 5.660 | 4.684 | +0,85 / +0,60 / +0,57 ms | +1,37 ms | 351 µs | 153 + 603 MB |
| Kaeso 0.10.3 | 5.587 | 4.845 | +0,94 / +0,65 / +0,58 ms | +1,23 ms | 357 µs | 115 + 531 MB |
| Kaeso 0.8.0 | 5.387 | 4.740 | +0,78 / +0,59 / +0,57 ms | +1,31 ms | 371 µs | 140 + 599 MB |

- **0.10.3 zu 0.10.4:** Mit Anfrageprotokollen 3 % weniger Anfragen pro Sekunde, im Median 4.684 gegen 4.845; die Runden von 0.8.0 überschneiden sich mit beiden. Ohne Anfrageprotokolle lag der höchste Speicher von 0.10.4 unter Volllast in jeder Runde höher: im Median 121 gegen 113 MB. Der seiner Datenbanken ebenso, 593 gegen 525 MB. Die Runden von 0.10.4 überschneiden sich bei beiden mit denen von 0.8.0, und 0.10.3 erreichte in seinem eigenen Lauf 164 und 622 MB.
- **0.8.0 zu 0.10.3:** Ohne Anfrageprotokolle lag der höchste Speicher der Datenbanken von 0.10.3 niedriger, im Median 525 gegen 559 MB. Mit Anfrageprotokollen lag der des Gateways selbst höher, im Median 274 gegen 229 MB.
- **Überall sonst** in dieser Tabelle überschneiden sich die Runden, auch bei den Anfragen pro Sekunde ohne Anfrageprotokolle. Ohne Anfrageprotokolle zeigen die Runden also keine Änderung der Anfragen pro Sekunde von 0.10.4 gegenüber beiden.

Die Runden zeigen nicht die Ursache einer Änderung. Die früheren Läufe, [0.10.3](https://kaeso.app/de/benchmarks/0.10.3), [0.10.2](https://kaeso.app/de/benchmarks/0.10.2), [0.8.0](https://kaeso.app/de/benchmarks/0.8.0), [0.7.9](https://kaeso.app/de/benchmarks/0.7.9), [0.7.5](https://kaeso.app/de/benchmarks/0.7.5), [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0), liefen auf anderen Maschinen desselben Typs und bleiben mit ihren Skripten und Rohdaten veröffentlicht. Kaesos eigener Benchmark misst jedes Release gegen das vorige; seine Berichte stehen in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

## Was jedes Gateway tat

Jedes Gateway lief so, wie sein Projekt es ausliefert, gegen den Mock im Format Anthropic Messages:

| Gateway | Bei jeder Anfrage geprüft | Gespeichert |
| --- | --- | --- |
| Kaeso 0.10.4 | Den [API-Schlüssel](../console/api-keys.md) eines Projekts und die Modelle, die das Projekt erlaubt | Nutzung in PostgreSQL; keine Anfrageprotokolle |
| Kaeso 0.10.4, Anfrageprotokolle an | Dasselbe | Nutzung in PostgreSQL und jede Anfrage in ClickHouse |
| LiteLLM Rust, `main` bei `c88f817`, unveröffentlicht | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| LiteLLM Python 1.114.2 | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| Bifrost 2.9.2 | Keinen Schlüssel | Nichts; Logging und Stores aus |
| Portkey 1.15.2 | Keinen Schlüssel | Nichts; Logging aus |

## Wie es lief

- **Maschine:** eine DigitalOcean CPU-Optimized c-4 mit 4 dedizierten vCPUs (Intel Xeon Platinum 8280, 2,7 GHz), 8 GB Speicher, Ubuntu 24.04 und Docker, in London, am 21. Dezember 2026. Vor dem Lauf wurden ihre geplanten Jobs, Paket-Updates, snapd und die Agents des Anbieters abgeschaltet, ebenso Transparent Huge Pages und das Auslagern. Ihr Xeon unterscheidet sich von dem des 0.10.3-Laufs (Platinum 8168) und ist älter als der des 0.8.0-Laufs (Platinum 8358). Dasselbe Kaeso 0.8.0 schaffte hier 5.387 Anfragen pro Sekunde gegenüber 7.037 dort, 23 % weniger. Der Treiber schaffte direkt zum Mock etwa 26.900 gegenüber etwa 28.000, und jedes Gateway schaffte weniger Anfragen pro Sekunde als in jenem Lauf.
- **Kerne:** Jedes Gateway lief in Docker im Host-Netzwerk, fest auf zwei Kernen. Mock, Lasttreiber und Kaesos Datenbanken liefen auf den anderen beiden.
- **Benchmark:** `BerriAI/ai-gateway-bench` bei `44365ca`, Mock-Anbieter und Treiber unverändert: `load-probe` für Anfragen, `run_http_bench.py` für Streams und `session_runner.py` für Sitzungen.
- **Mock-Anbieter:** das erste Token nach 20 ms, dann 40 Tokens im Abstand von 5 ms. Im Kapazitätslauf antwortet er sofort.
- **Last:** 1, 4, 16 und 64 Clients mit 1.000, 2.000, 4.000 und 16.000 Anfragen pro Runde.
- **Runden:** drei, die Gateways in jeder Runde neu zufällig geordnet. Jedes Gateway wurde direkt nach einem direkten Lauf derselben Form gemessen.
- **CPU und Speicher:** jeder Prozess im Container des Gateways, viermal pro Sekunde gelesen, und ebenso seine Datenbanken.

Die Images liefen mit diesen Digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.4@sha256:f64b005259ea96044871339cf51fb6153acc83d0cf332490cac361e76539b017
ghcr.io/logicplanes/kaeso-gateway:0.10.3@sha256:9b2d7a43c0ec89f8ee2c7861669be4f17a41527f617e89e836dabf5082f1c83c
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.2@sha256:bbd6a42197374609fba9da8ca2e4a48d96cae2c60662d94ecd4627fe3481bec3
maximhq/bifrost:v2.9.2@sha256:1d0a243bf1d1c3e52c4673e0b8a0fca937774c3172e46023d1b5865cde76352e
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust hat noch kein veröffentlichtes Image. Es wurde aus `BerriAI/litellm` bei `c88f817`, dem neuesten Commit von `main`, als der Lauf festgelegt wurde, mit `rust:1.98.0` gebaut. Es schaffte hier 1.061 Anfragen pro Sekunde gegenüber 695 im 0.10.3-Lauf. In einer Nebenmessung auf derselben Maschine schaffte `a4a4cc5`, der Commit des 0.10.3-Laufs, 1.026 gegenüber 1.021 von `c88f817`. Der Anstieg kommt also von dieser Maschine; die Nebenmessung liegt bei den Rohdaten.

> [!IMPORTANT]
> Der Autor von Kaeso hat diesen Benchmark auf einer Maschine gemessen. BerriAI nennt seine eigenen veröffentlichten Ergebnisse Single-Host und vom Anbieter gemessen; das gilt hier genauso. Messen Sie selbst nach, bevor Sie sich darauf verlassen.

## Selbst messen

Nehmen Sie eine frische Ubuntu-24.04-Maschine mit vier Kernen und arbeiten Sie als root. Das Setup installiert Docker, baut den Benchmark und LiteLLM Rust bei denselben Commits und lädt jedes Image über seinen Digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.4/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Drei Runden aller Gateways dauern etwa anderthalb Stunden, der Kapazitätslauf weitere 15 Minuten. Die Ergebnisse landen in `/root/out` und `/root/cap`. Jede Kaeso-Version ist ein eigenes Gateway, `kaeso-0.10.4`, `kaeso-logs-0.10.4` und so weiter; nennen Sie Gateways nach `run.py`, um nur diese zu messen. Absolute Zahlen ändern sich von Maschine zu Maschine; vergleichen Sie Gateways aus demselben Lauf.

## Nächste Schritte

- [Anforderungen](requirements.md): Bemessen Sie den Server für den Verkehr, den Sie erwarten.
- [Mehrere Gateways](scaling.md): Betreiben Sie weitere Gateways, wenn eines nicht reicht.
- [Gateway-Benchmark](../development/benchmark.md): Messen Sie Kaeso allein mit Streams, Abbrüchen und langsamen Apps.
