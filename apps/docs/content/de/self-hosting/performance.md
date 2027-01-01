---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Agentgateway, GoModel, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.12.7 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Agentgateway, GoModel, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso Kaeso 0.12.2, 0.10.5 und 0.8.0. Unter Volllast liegt Agentgateway vorn: 8.841 Anfragen pro Sekunde, Kaeso schafft 8.407. Agentgateway und GoModel liefern außerdem das erste Token früher und brauchen weniger Speicher.

Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden, außer im 20-Runden-Test der Kaeso-Versionen. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## Kapazität

Diese Zahlen stammen von 64 Clients gegen einen Mock, der sofort antwortet, jedes Gateway auf denselben zwei dedizierten Kernen. Derselbe Treiber schaffte direkt zum Mock etwa 24.800 Anfragen pro Sekunde, also lief jedes Gateway an seiner eigenen Grenze:

| Gateway | Anfragen/s | Latenz p50 / p99 | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | 8.407 | 7,4 / 11,9 ms | 236 µs | 134 + 263 MB |
| Kaeso 0.12.7, Anfrageprotokolle an | 6.646 | 9,3 / 16,8 ms | 294 µs | 263 + 1.240 MB |
| Agentgateway 1.9.0 | 8.841 | 7,2 / 10,4 ms | 225 µs | 59 MB |
| GoModel 0.2.16 | 4.672 | 12,9 / 33,3 ms | 409 µs | 62 MB |
| Bifrost 2.10.0 | 2.308 | 24,5 / 59,1 ms | 863 µs | 628 MB |
| LiteLLM Rust 1.116.0 | 675 | 93,5 / 165,3 ms | 2.946 µs | 129 MB |
| Portkey 1.15.2 | 665 | 93,2 / 145,4 ms | 1.714 µs | 290 MB |
| LiteLLM Python 1.116.0 | 86 | 764,1 / 955,1 ms | 23.296 µs | 2.985 MB |

Die CPU pro Anfrage ist die des Gateways. Kaesos Speicher ist der des Gateways plus der seiner Datenbanken: PostgreSQL und Valkey, mit Anfrageprotokollen auch ClickHouse. Die anderen Gateways liefen ohne Datenbank. Der höchste Speicher ist der höchste Wert der drei Runden. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt die Spanne jeder Runde.

## Zusätzliche Latenz

Zusätzliche Latenz ist die Zeit einer Anfrage durch das Gateway minus die Zeit derselben Anfrage direkt zum Mock. Der Mock antwortet wie ein schneller Anbieter in etwa 22 ms. Jede Zelle zeigt p50 / p99:

| Gateway | 1 Client | 4 Clients | 16 Clients |
| --- | --- | --- | --- |
| Kaeso 0.12.7 | +0,58 / +1,05 ms | +0,50 / +1,67 ms | +0,50 / +1,71 ms |
| Kaeso 0.12.7, Anfrageprotokolle an | +0,52 / +2,28 ms | +0,48 / +1,47 ms | +0,52 / +1,67 ms |
| Agentgateway 1.9.0 | +0,50 / +0,59 ms | +0,45 / +0,90 ms | +0,38 / +0,75 ms |
| GoModel 0.2.16 | +0,65 / +1,51 ms | +0,37 / +1,84 ms | +0,23 / +2,55 ms |
| Bifrost 2.10.0 | +1,18 / +1,58 ms | +0,96 / +2,44 ms | +0,67 / +3,34 ms |
| LiteLLM Rust 1.116.0 | +2,40 / +3,04 ms | +4,08 / +8,17 ms | +6,8 / +17,6 ms |
| Portkey 1.15.2 | +2,15 / +5,42 ms | +1,30 / +7,79 ms | +4,4 / +23,2 ms |
| LiteLLM Python 1.116.0 | +21,6 / +25,1 ms | +26,3 / +54,6 ms | +164 / +219 ms |

Eine Zeile für 64 Clients fehlt. Bei dieser Last teilen sich Mock und Treiber zwei Kerne und kommen nicht über etwa 2.900 Anfragen pro Sekunde. Den direkten Lauf abzuziehen, würde dann die Zeit jedes Gateways zu klein ausweisen; diese Last misst stattdessen die Kapazitätstabelle.

## Streams und Agent-Sitzungen

Der Streaming-Lauf sendet 200 gestreamte Anfragen bei 16 Clients. Die Sitzungsläufe spielen eine aufgezeichnete Claude-Code-Sitzung und eine aufgezeichnete Codex-Sitzung ab, je 30 Turns. Die zusätzliche Zeit einer Sitzung ist ihre Gesamtzeit durch das Gateway minus direkt zum Mock:

| Gateway | Zusätzliche Zeit bis zum ersten Token | Chunk-Abstand p99 | Claude-Code-Sitzung | Codex-Sitzung |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | +1,07 ms | 8,5 ms | +41,9 ms | +31,3 ms |
| Kaeso 0.12.7, Anfrageprotokolle an | +0,99 ms | 8,6 ms | +43,4 ms | +61,6 ms |
| Agentgateway 1.9.0 | +0,45 ms | 8,4 ms | +31,2 ms | +29,5 ms |
| GoModel 0.2.16 | +0,51 ms | 8,2 ms | +70,3 ms | +67,0 ms |
| Bifrost 2.10.0 | +2,05 ms | 8,5 ms | +149,5 ms | +99,0 ms |
| LiteLLM Rust 1.116.0 | +2,15 ms | 39,9 ms | +101,8 ms | +106,4 ms |
| Portkey 1.15.2 | +27,72 ms | 8,9 ms | +101,4 ms | +128,4 ms |
| LiteLLM Python 1.116.0 | +78,40 ms | 39,2 ms | +707,5 ms | +721,5 ms |

Direkt zum Mock liegt der Chunk-Abstand im p99 bei 7,7 bis 8,3 ms. Jede gestreamte Sitzung lieferte durch jedes Gateway gültige Tool-Aufrufe.

## Wo andere Gateways vorn liegen

Aufgeführt ist, was in jeder Runde besser ausfiel als Kaeso ohne Anfrageprotokolle:

- **Anfragen unter Volllast:** Agentgateway schaffte 8.841 pro Sekunde, Kaeso 8.407.
- **Latenz unter Volllast:** Agentgateway brauchte im Median 7,2 ms und im p99 10,4 ms, Kaeso 7,4 und 11,9 ms.
- **CPU unter Volllast:** Agentgateway brauchte 225 µs pro Anfrage, Kaeso 236 µs.
- **Erstes Token:** Agentgateway brauchte zusätzlich 0,45 ms und GoModel 0,51 ms, Kaeso 1,07 ms.
- **Eine Anfrage nach der anderen:** Agentgateway brauchte im Median zusätzlich 0,50 ms und im p99 0,59 ms, Kaeso 0,58 und 1,05 ms.
- **16 Anfragen gleichzeitig:** GoModel brauchte im Median zusätzlich 0,23 ms, Kaeso 0,50 ms.
- **Speicher über den ganzen Benchmark:** Agentgateway erreichte 59 MB, GoModel 63 MB, LiteLLM Rust 129 MB und Portkey 291 MB, alle ohne Datenbank. Kaeso erreichte 150 MB, sein PostgreSQL und Valkey belegten weitere 263 MB.

Agentgateway brauchte außerdem mit 4 und 16 Clients und in beiden Agent-Sitzungen weniger Zusatzzeit, GoModel im Median mit 4 Clients. Diese Runden überschneiden sich mit denen von Kaeso.

Mit jeder Anfrage in ClickHouse protokolliert, schaffte Kaeso 21 % weniger Anfragen pro Sekunde als ohne, und seine Datenbanken belegten 1.240 MB. Kaeso prüft bei jeder Anfrage den Schlüssel und [jedes Limit und Budget](../concepts/limits.md), das für sie gilt.

## 0.12.2 gegen 0.10.7 und 0.8.0

Die veröffentlichten Images von Kaeso 0.12.2, 0.10.7 und 0.8.0 liefen über 20 gepaarte Runden gegeneinander, auf einer anderen Maschine als der Rest dieser Seite. 0.12.2 zeigt bei Anfragen pro Sekunde, CPU und zusätzlicher Zeit keinen Unterschied zu 0.10.7. Mit Anfrageprotokollen liegt sein höchster Speicher 24 % niedriger. Dies sind die Mittelwerte gegen 0.10.7, jede Differenz mit ihrem 99-%-Intervall:

| Ohne Anfrageprotokolle | 0.10.7 | 0.12.2 | Differenz |
| --- | --- | --- | --- |
| Anfragen/s unter Volllast | 7.203 | 7.323 | +1,7 % (−7,8 bis +11,2), enthält null |
| CPU pro Anfrage unter Volllast | 279 µs | 274 µs | −1,9 % (−11,1 bis +7,3), enthält null |
| Höchster Speicher unter Volllast | 129 MB | 133 MB | +3,8 % (−11,7 bis +19,2), enthält null |
| Zusätzlich p50, 1 Client | 1,02 ms | 1,03 ms | +0,01 ms (−0,06 bis +0,09), enthält null |
| Zusätzlich p99, 16 Clients | 1,59 ms | 1,57 ms | −0,02 ms (−0,22 bis +0,18), enthält null |

| Mit Anfrageprotokollen | 0.10.7 | 0.12.2 | Differenz |
| --- | --- | --- | --- |
| Anfragen/s unter Volllast | 6.044 | 5.900 | −2,4 % (−9,9 bis +5,1), enthält null |
| CPU pro Anfrage unter Volllast | 331 µs | 339 µs | +2,4 % (−5,2 bis +10,0), enthält null |
| Höchster Speicher unter Volllast | 285 MB | 217 MB | −23,7 % (−34,7 bis −12,8) |
| Zusätzlich p50, 1 Client | 1,00 ms | 0,95 ms | −0,05 ms (−0,11 bis +0,02), enthält null |
| Zusätzlich p99, 16 Clients | 1,83 ms | 1,87 ms | +0,04 ms (−0,18 bis +0,26), enthält null |

- **Gegen 0.8.0:** Ohne Anfrageprotokolle schafft 0.12.2 68 % mehr Anfragen pro Sekunde (+57,5 bis +78,6 %) und braucht 40 % weniger CPU pro Anfrage. Mit ihnen schafft es 51 % mehr (+42,9 bis +60,0 %). Der Gewinn kam mit 0.10.7, dessen Images als erste mit einem aufgezeichneten Profil gebaut wurden.
- **Reserve für die Last:** Drei Grenzen standen vor dem Lauf fest, alle wurden eingehalten. Kein Teil der Last nutzte mehr als die Hälfte seiner CPUs, und die direkten Läufe schafften im Mittel mindestens 3,3-mal so viele Anfragen wie das Gateway. Mit der Hälfte der CPUs für die Last änderten sich die Anfragen pro Sekunde um 4,0 % ohne und um −4,2 % mit Anfrageprotokollen. Die Grenze lag bei 5 %.
- **Maschine:** ein Basic-Droplet von DigitalOcean mit Premium-AMD-CPUs, 8 geteilten vCPUs und 16 GB Speicher, in New York am 30. Dezember 2026. Das Gateway hatte zwei der vCPUs.

Vergleichen Sie diese Zahlen nicht mit den anderen auf dieser Seite: Die Maschine ist eine andere, und die Last hatte sechs ihrer CPUs statt zwei. [kaeso.app/benchmarks/0.12.2-paired](https://kaeso.app/de/benchmarks/0.12.2-paired) zeigt jeden Vergleich, die Rohdaten und die Skripte.

### Die Versionen neben den anderen Gateways

Kaeso 0.12.2, 0.10.5 und 0.8.0 liefen im Vergleich jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. Die Tabelle zeigt die Mediane aus drei Runden, beim Speicher die höchste Runde:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.12.7 | 8.407 | 6.646 | +0,58 / +0,50 / +0,50 ms | +1,71 ms | 236 µs | 134 + 263 MB |
| Kaeso 0.12.2 | 8.034 | 6.595 | +0,57 / +0,55 / +0,49 ms | +0,91 ms | 246 µs | 152 + 322 MB |
| Kaeso 0.10.5 | 5.528 | 4.437 | +0,81 / +0,64 / +0,51 ms | +1,89 ms | 361 µs | 187 + 580 MB |
| Kaeso 0.8.0 | 5.411 | 4.514 | +0,80 / +0,64 / +0,54 ms | +1,32 ms | 368 µs | 140 + 614 MB |

Bei jedem Wert dieser Tabelle überschneiden sich die Runden von 0.12.7 und 0.12.2, hier zeigt dieser Lauf also keinen Unterschied zwischen ihnen. Der Median der Latenz unter Volllast lag in jeder Runde von 0.12.7 etwas niedriger: bei 7,4 statt 7,7 ms. So wenige Runden klären die großen Abstände zwischen Gateways, aber keine kleinen Schritte zwischen Versionen. Das können die 20 gepaarten Runden besser.

### Frühere Läufe

- **Neben anderen Gateways:** [0.12.2](https://kaeso.app/de/benchmarks/0.12.2), [0.10.5](https://kaeso.app/de/benchmarks/0.10.5), [0.10.4](https://kaeso.app/de/benchmarks/0.10.4), [0.10.3](https://kaeso.app/de/benchmarks/0.10.3), [0.10.2](https://kaeso.app/de/benchmarks/0.10.2), [0.8.0](https://kaeso.app/de/benchmarks/0.8.0), [0.7.9](https://kaeso.app/de/benchmarks/0.7.9), [0.7.5](https://kaeso.app/de/benchmarks/0.7.5), [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0). Sie liefen auf anderen Maschinen desselben Typs.
- **Kaesos Versionen über 20 gepaarte Runden:** [0.11.1](https://kaeso.app/de/benchmarks/0.11.1) und [0.10.7](https://kaeso.app/de/benchmarks/0.10.7).
- **Jedes Release gegen das vorige:** [kaeso.app/benchmarks/releases](https://kaeso.app/de/benchmarks/releases), gemessen mit Kaesos eigenem Benchmark; seine Berichte stehen in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

Alle bleiben mit ihren Skripten und Rohdaten veröffentlicht.

## Was jedes Gateway tat

Der Lauf hat jedes Gateway aus der eigenen Liste des Benchmarks und die, die dort mit einer lauffähigen Konfiguration vorgeschlagen sind: Agentgateway und GoModel. Alle antworteten im Format Anthropic Messages, gegen denselben Mock:

| Gateway | Einstellungen | Bei jeder Anfrage geprüft | Gespeichert |
| --- | --- | --- | --- |
| Kaeso 0.12.7 | Die Voreinstellungen | Den [API-Schlüssel](../console/api-keys.md) eines Projekts und die Modelle, die das Projekt erlaubt | Nutzung in PostgreSQL; keine Anfrageprotokolle |
| Kaeso 0.12.7, Anfrageprotokolle an | Die Voreinstellungen | Dasselbe | Nutzung in PostgreSQL und jede Anfrage in ClickHouse |
| LiteLLM Rust 1.116.0 | Das Rust-Gateway im Release-Image von LiteLLM, so wie BerriAI es für diesen Benchmark startet | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| Agentgateway 1.9.0 | Die Konfiguration, die sein Betreuer für den Benchmark vorgeschlagen hat, mit `RUST_LOG=warn` | Keinen Schlüssel | Nichts; keine Zeile pro Anfrage |
| GoModel 0.2.16 | Die Einstellungen, die BerriAI für den Benchmark vorgeschlagen hat | Keinen Schlüssel | Nichts; Logging und Nutzungserfassung aus |
| Bifrost 2.10.0 | `GOGC=200` und `GOMEMLIMIT=7200MiB`, wie es seine Docker-Anleitung für den Produktivbetrieb nennt | Keinen Schlüssel | Nichts; Logging und Stores aus |
| Portkey 1.15.2 | Die Voreinstellungen | Keinen Schlüssel | Nichts; Logging aus |
| LiteLLM Python 1.116.0 | Zwei Worker, wie es LiteLLMs Anleitung für eine einzelne Maschine nennt | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |

- **Zwei Worker für LiteLLM Python:** einer pro Kern. In den Läufen bis 0.10.5 war es einer.
- **Die Einstellungen des Laufs von 0.12.2:** Vor jenem Lauf wurden Bifrost und Agentgateway mit je zwei Einstellungen gemessen, und die schnellere zählte. Dieser Lauf hat sie übernommen, ohne neu zu messen. Die Zahlen der anderen stehen in den Rohdaten [jenes Laufs](https://kaeso.app/de/benchmarks/0.12.2).

## Wie es lief

- **Maschine:** eine DigitalOcean CPU-Optimized c-4 mit 4 dedizierten vCPUs (Intel Xeon Platinum 8168, 2,7 GHz), 8 GB Speicher, Ubuntu 24.04 und Docker, in London, am 1. Januar 2027. Vor dem Lauf wurden ihre geplanten Jobs, Paket-Updates, snapd und die Agents des Anbieters abgeschaltet, ebenso Transparent Huge Pages und das Auslagern.
- **Kerne:** Jedes Gateway lief in Docker im Host-Netzwerk, fest auf zwei Kernen. Mock, Lasttreiber und Kaesos Datenbanken liefen auf den anderen beiden.
- **Benchmark:** `BerriAI/ai-gateway-bench` bei `44365ca`, Mock-Anbieter und Treiber unverändert: `load-probe` für Anfragen, `run_http_bench.py` für Streams und `session_runner.py` für Sitzungen.
- **Mock-Anbieter:** das erste Token nach 20 ms, dann 40 Tokens im Abstand von 5 ms. Im Kapazitätslauf antwortet er sofort.
- **Last:** 1, 4, 16 und 64 Clients mit 1.000, 2.000, 4.000 und 16.000 Anfragen pro Runde.
- **Runden:** drei. Fünf waren für den Fall geplant, dass die Anfragen pro Sekunde eines Gateways um mehr als ein Zehntel streuen; die größte Streuung war 7,6 %. Jede Runde nahm die Gateways in neuer zufälliger Reihenfolge. Jedes Gateway wurde direkt nach einem direkten Lauf derselben Form gemessen.
- **CPU und Speicher:** jeder Prozess im Container des Gateways, viermal pro Sekunde gelesen, und ebenso seine Datenbanken.

Die Images liefen mit diesen Digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.12.7@sha256:ee630b59389b7bd38480e8a1eed5c9388001a86f9be6ee2aa3badaea329b2512
ghcr.io/logicplanes/kaeso-gateway:0.12.2@sha256:54504ec67259df725f51440547fa09bab63948c8249f9ba7171cffb46c78c20f
ghcr.io/logicplanes/kaeso-gateway:0.10.5@sha256:e6675a2bf4be4a590524be3c9efdaa4b19ec06ac0122dfe023c30e06fed8d3c6
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.116.0@sha256:3da50b8ad7c69c7188b1da1bde3c42f0b60d87abdf4d931a374e916dfc041c31
maximhq/bifrost:v2.10.0@sha256:b10c0e416b5f893f12e9349bd6468cb9e98fd9c2ca24fdeaa1799c6c117b47fc
enterpilot/gomodel:0.2.16@sha256:d6c65aadf61ba2a9dda762d344d6e352341d7d98aa4f23ff497953247f1ad608
ghcr.io/agentgateway/agentgateway:v1.9.0@sha256:0901adf21d6f3826ecefb63724e1501704815eb7e60fd09e9382200624f10673
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust liegt im Release-Image von LiteLLM, daher wurde nichts aus dem Quellcode gebaut. Die Läufe bis 0.10.5 hatten es aus `main` gebaut.

> [!IMPORTANT]
> Der Autor von Kaeso hat diesen Benchmark auf einer Maschine gemessen. BerriAI nennt seine eigenen veröffentlichten Ergebnisse Single-Host und vom Anbieter gemessen; das gilt hier genauso. Messen Sie selbst nach, bevor Sie sich darauf verlassen.

## Selbst messen

Nehmen Sie eine frische Ubuntu-24.04-Maschine mit vier Kernen, auf die Sie verzichten können, und arbeiten Sie als root. Das Setup installiert Docker, baut den Benchmark beim selben Commit und lädt jedes Image über seinen Digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.12.7/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
bash kaeso-gateway-bench/measure.sh
```

Das dauert etwa 2,2 Stunden; Tabellen und Rohdaten landen in `/root/download`. Jede Kaeso-Version ist ein eigenes Gateway, `kaeso-0.12.7`, `kaeso-logs-0.12.7` und so weiter; nennen Sie Gateways nach `run.py`, um nur diese zu messen. Absolute Zahlen ändern sich von Maschine zu Maschine; vergleichen Sie Gateways aus demselben Lauf.

## Nächste Schritte

- [Anforderungen](requirements.md): Bemessen Sie den Server für den Verkehr, den Sie erwarten.
- [Mehrere Gateways](scaling.md): Betreiben Sie weitere Gateways, wenn eines nicht reicht.
- [Gateway-Benchmark](../development/benchmark.md): Messen Sie Kaeso allein mit Streams, Abbrüchen und langsamen Apps.
