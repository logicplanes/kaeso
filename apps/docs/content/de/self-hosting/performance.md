---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.10.2 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso Kaeso 0.8.0, 0.8.1, 0.9.0, 0.10.0 und 0.10.1. Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## Kapazität

Diese Zahlen stammen von 64 Clients gegen einen Mock, der sofort antwortet, jedes Gateway auf denselben zwei dedizierten Kernen. Derselbe Treiber schaffte direkt zum Mock etwa 24.100 Anfragen pro Sekunde, also lief jedes Gateway an seiner eigenen Grenze:

| Gateway | Anfragen/s | Latenz p50 / p99 | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | 5.069 | 12,4 / 19,8 ms | 393 µs | 118 + 577 MB |
| Kaeso 0.10.2, Anfrageprotokolle an | 4.148 | 15,0 / 28,0 ms | 475 µs | 239 + 1.513 MB |
| LiteLLM Rust, main bei `f1b9727` | 698 | 90,4 / 160,8 ms | 2.851 µs | 122 MB |
| Bifrost 2.9.1 | 2.098 | 28,0 / 66,6 ms | 948 µs | 444 MB |
| Portkey 1.15.2 | 643 | 96,4 / 151,7 ms | 1.758 µs | 302 MB |
| LiteLLM Python 1.114.0 | 42 | 1.708,3 / 2.140,6 ms | 24.033 µs | 947 MB |

Die CPU pro Anfrage ist die des Gateways. Kaesos Speicher ist der des Gateways plus der seiner Datenbanken: PostgreSQL und Valkey, mit Anfrageprotokollen auch ClickHouse. Die anderen Gateways liefen ohne Datenbank. Der höchste Speicher ist der höchste Wert der drei Runden. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt die Spanne jeder Runde.

## Zusätzliche Latenz

Zusätzliche Latenz ist die Zeit einer Anfrage durch das Gateway minus die Zeit derselben Anfrage direkt zum Mock. Der Mock antwortet wie ein schneller Anbieter in etwa 22 ms. Jede Zelle zeigt p50 / p99:

| Gateway | 1 Client | 4 Clients | 16 Clients |
| --- | --- | --- | --- |
| Kaeso 0.10.2 | +0,89 / +1,49 ms | +0,89 / +1,69 ms | +0,68 / +1,37 ms |
| Kaeso 0.10.2, Anfrageprotokolle an | +0,91 / +2,63 ms | +0,64 / +2,65 ms | +0,54 / +2,02 ms |
| LiteLLM Rust, main bei `f1b9727` | +2,50 / +3,37 ms | +4,58 / +8,58 ms | +6,3 / +17,9 ms |
| Bifrost 2.9.1 | +1,37 / +1,67 ms | +1,46 / +3,10 ms | +0,85 / +4,63 ms |
| Portkey 1.15.2 | +2,46 / +5,48 ms | +1,64 / +9,57 ms | +5,1 / +25,3 ms |
| LiteLLM Python 1.114.0 | +23,4 / +29,2 ms | +71,0 / +90,2 ms | +349 / +435 ms |

Eine Zeile für 64 Clients fehlt. Bei dieser Last teilen sich Mock und Treiber zwei Kerne und kommen nicht über etwa 2.900 Anfragen pro Sekunde. Den direkten Lauf abzuziehen, würde dann die Zeit jedes Gateways zu klein ausweisen; diese Last misst stattdessen die Kapazitätstabelle.

## Streams und Agent-Sitzungen

Der Streaming-Lauf sendet 200 gestreamte Anfragen bei 16 Clients. Die Sitzungsläufe spielen eine aufgezeichnete Claude-Code-Sitzung und eine aufgezeichnete Codex-Sitzung ab, je 30 Turns. Die zusätzliche Zeit einer Sitzung ist ihre Gesamtzeit durch das Gateway minus direkt zum Mock:

| Gateway | Zusätzliche Zeit bis zum ersten Token | Chunk-Abstand p99 | Claude-Code-Sitzung | Codex-Sitzung |
| --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | +1,14 ms | 8,4 ms | +53,5 ms | +50,8 ms |
| Kaeso 0.10.2, Anfrageprotokolle an | +1,33 ms | 9,0 ms | +62,7 ms | +62,6 ms |
| LiteLLM Rust, main bei `f1b9727` | +2,33 ms | 39,8 ms | +112,7 ms | +105,6 ms |
| Bifrost 2.9.1 | +2,00 ms | 8,6 ms | +160,2 ms | +115,5 ms |
| Portkey 1.15.2 | +28,14 ms | 9,3 ms | +130,4 ms | +141,0 ms |
| LiteLLM Python 1.114.0 | +412,67 ms | 67,8 ms | +742,3 ms | +719,1 ms |

Direkt zum Mock liegt der Chunk-Abstand bei 8,1 ms im p99. Jede gestreamte Sitzung lieferte durch jedes Gateway gültige Tool-Aufrufe.

## Wo andere Gateways vorn liegen

- **Speicher:** LiteLLM Rust kam nie über 122 MB und braucht keine Datenbank. Kaeso erreichte über den ganzen Benchmark 144 MB, und seine PostgreSQL und Valkey belegten weitere 577 MB.
- **Anfrageprotokolle:** Mit jeder Anfrage in ClickHouse schaffte Kaeso 18 % weniger Anfragen pro Sekunde, und seine Datenbanken belegten 1.513 MB.

## Jedes Release seit 0.8.0 auf einer Maschine

Kaeso 0.8.0, 0.8.1, 0.9.0, 0.10.0, 0.10.1 und 0.10.2 liefen in diesem Lauf jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. So vergleichen sich die Versionen Zahl für Zahl, ohne die Maschine oder die Stunde dazwischen. Ein Schritt zählt nur, wo sich die Runden zweier Versionen nicht überschneiden:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.10.2 | 5.069 | 4.148 | +0,89 / +0,89 / +0,68 ms | +1,37 ms | 393 µs | 118 + 577 MB |
| Kaeso 0.10.1 | 5.189 | 4.180 | +0,89 / +0,94 / +0,51 ms | +1,42 ms | 384 µs | 116 + 573 MB |
| Kaeso 0.10.0 | 5.115 | 4.171 | +0,92 / +0,82 / +0,67 ms | +1,71 ms | 389 µs | 126 + 584 MB |
| Kaeso 0.9.0 | 5.069 | 4.057 | +0,96 / +0,87 / +0,72 ms | +2,11 ms | 391 µs | 151 + 588 MB |
| Kaeso 0.8.1 | 5.201 | 4.133 | +0,95 / +0,88 / +0,72 ms | +1,85 ms | 383 µs | 120 + 555 MB |
| Kaeso 0.8.0 | 5.215 | 4.186 | +0,91 / +0,87 / +0,79 ms | +1,54 ms | 383 µs | 125 + 545 MB |

- **0.10.0 zu 0.10.1:** ein niedrigerer Median bei einem Client, +0,89 gegen +0,92 ms.
- **Jeder andere Schritt:** Die Runden jedes Versionspaars überschneiden sich in jeder Spalte dieser Tabelle, auch bei der Kapazität mit und ohne Anfrageprotokolle.

Die Runden zeigen nicht die Ursache einer Änderung. Die früheren Läufe, [0.8.0](https://kaeso.app/de/benchmarks/0.8.0), [0.7.9](https://kaeso.app/de/benchmarks/0.7.9), [0.7.5](https://kaeso.app/de/benchmarks/0.7.5), [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0), liefen auf anderen Maschinen desselben Typs und bleiben mit ihren Skripten und Rohdaten veröffentlicht. Kaesos eigener Benchmark misst jedes Release gegen das vorige; seine Berichte stehen in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

## Was jedes Gateway tat

Jedes Gateway lief so, wie sein Projekt es ausliefert, gegen den Mock im Format Anthropic Messages:

| Gateway | Bei jeder Anfrage geprüft | Gespeichert |
| --- | --- | --- |
| Kaeso 0.10.2 | Den [API-Schlüssel](../console/api-keys.md) eines Projekts und die Modelle, die das Projekt erlaubt | Nutzung in PostgreSQL; keine Anfrageprotokolle |
| Kaeso 0.10.2, Anfrageprotokolle an | Dasselbe | Nutzung in PostgreSQL und jede Anfrage in ClickHouse |
| LiteLLM Rust, `main` bei `f1b9727`, unveröffentlicht | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| LiteLLM Python 1.114.0 | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| Bifrost 2.9.1 | Keinen Schlüssel | Nichts; Logging und Stores aus |
| Portkey 1.15.2 | Keinen Schlüssel | Nichts; Logging aus |

## Wie es lief

- **Maschine:** eine DigitalOcean CPU-Optimized c-4 mit 4 dedizierten vCPUs (Intel Xeon Platinum 8168, 2,7 GHz), 8 GB Speicher, Ubuntu 24.04 und Docker, in London, am 17. Dezember 2026. Vor dem Lauf wurden ihre geplanten Jobs, Paket-Updates, snapd und die Agents des Anbieters abgeschaltet, ebenso Transparent Huge Pages und das Auslagern. Ihr Xeon ist älter als der des 0.8.0-Laufs (Platinum 8358): Dasselbe Kaeso 0.8.0 schaffte hier 5.215 Anfragen pro Sekunde gegenüber 7.037 dort, etwa ein Viertel weniger. Der Treiber schaffte direkt zum Mock etwa 24.100 gegenüber etwa 28.000; deshalb liegen die Zahlen jedes Gateways niedriger als in jenem Lauf.
- **Kerne:** Jedes Gateway lief in Docker im Host-Netzwerk, fest auf zwei Kernen. Mock, Lasttreiber und Kaesos Datenbanken liefen auf den anderen beiden.
- **Benchmark:** `BerriAI/ai-gateway-bench` bei `44365ca`, Mock-Anbieter und Treiber unverändert: `load-probe` für Anfragen, `run_http_bench.py` für Streams und `session_runner.py` für Sitzungen.
- **Mock-Anbieter:** das erste Token nach 20 ms, dann 40 Tokens im Abstand von 5 ms. Im Kapazitätslauf antwortet er sofort.
- **Last:** 1, 4, 16 und 64 Clients mit 1.000, 2.000, 4.000 und 16.000 Anfragen pro Runde.
- **Runden:** drei, die Gateways in jeder Runde neu zufällig geordnet. Jedes Gateway wurde direkt nach einem direkten Lauf derselben Form gemessen.
- **CPU und Speicher:** jeder Prozess im Container des Gateways, viermal pro Sekunde gelesen, und ebenso seine Datenbanken.

Die Images liefen mit diesen Digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.10.2@sha256:accdc5f846221c19ba68ad192e2ed5d73f1d5560b432e861cab9bbddc1933624
ghcr.io/logicplanes/kaeso-gateway:0.10.1@sha256:050ce2fed8f998bb33da6c65417af70a8217f8d064ee4569c3db9ee63873af5b
ghcr.io/logicplanes/kaeso-gateway:0.10.0@sha256:ba1fbde483ba1c14cd98ceb225e3476fae2f42b3707e7eb64815544ede1f43b0
ghcr.io/logicplanes/kaeso-gateway:0.9.0@sha256:5598251721f22ace77fda51b15da87f47725a8e141abc9369772e5df9fa285d7
ghcr.io/logicplanes/kaeso-gateway:0.8.1@sha256:d7f4d17b8d84c73c1f899f8a9a42468f5cd633cc1c9108259a59eec7ea85584a
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.114.0@sha256:083269b7619034e75be8fbbd04aa05abadcdd509cc48b786338bd81bf5754ab4
maximhq/bifrost:v2.9.1@sha256:f258ac001ad64e708be5b477f1648683cc1edc6dbe693aa48195a0526caa7fac
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust hat noch kein veröffentlichtes Image. Es wurde aus `BerriAI/litellm` bei `f1b9727`, dem neuesten Commit von `main`, als der Lauf festgelegt wurde, mit `rust:1.98.0` gebaut. Es schaffte hier 698 Anfragen pro Sekunde gegenüber 1.264 im 0.8.0-Lauf. In einer Nebenmessung auf derselben Maschine schaffte `197ede8`, der Commit des 0.8.0-Laufs, 705 gegenüber 681 von `f1b9727`; fast der ganze Rückgang kommt also von dieser Maschine. Die Nebenmessung liegt bei den Rohdaten.

> [!IMPORTANT]
> Der Autor von Kaeso hat diesen Benchmark auf einer Maschine gemessen. BerriAI nennt seine eigenen veröffentlichten Ergebnisse Single-Host und vom Anbieter gemessen; das gilt hier genauso. Messen Sie selbst nach, bevor Sie sich darauf verlassen.

## Selbst messen

Nehmen Sie eine frische Ubuntu-24.04-Maschine mit vier Kernen und arbeiten Sie als root. Das Setup installiert Docker, baut den Benchmark und LiteLLM Rust bei denselben Commits und lädt jedes Image über seinen Digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.10.2/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Drei Runden aller Gateways dauern etwa zweieinviertel Stunden, der Kapazitätslauf weitere 25 Minuten. Die Ergebnisse landen in `/root/out` und `/root/cap`. Jede Kaeso-Version ist ein eigenes Gateway, `kaeso-0.10.2`, `kaeso-logs-0.10.2` und so weiter; nennen Sie Gateways nach `run.py`, um nur diese zu messen. Absolute Zahlen ändern sich von Maschine zu Maschine; vergleichen Sie Gateways aus demselben Lauf.

## Nächste Schritte

- [Anforderungen](requirements.md): Bemessen Sie den Server für den Verkehr, den Sie erwarten.
- [Mehrere Gateways](scaling.md): Betreiben Sie weitere Gateways, wenn eines nicht reicht.
- [Gateway-Benchmark](../development/benchmark.md): Messen Sie Kaeso allein mit Streams, Abbrüchen und langsamen Apps.
