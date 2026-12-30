---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Agentgateway, GoModel, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.12.2 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Agentgateway, GoModel, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso Kaeso 0.12.1, 0.10.5 und 0.8.0. Unter Volllast liegt Kaeso gleichauf mit Agentgateway: 8.100 und 8.073 Anfragen pro Sekunde, mit überlappenden Runden. Agentgateway und GoModel liefern das erste Token früher und brauchen weniger Speicher.

Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden, außer im 20-Runden-Test der Kaeso-Versionen. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## Kapazität

Diese Zahlen stammen von 64 Clients gegen einen Mock, der sofort antwortet, jedes Gateway auf denselben zwei dedizierten Kernen. Derselbe Treiber schaffte direkt zum Mock etwa 24.900 Anfragen pro Sekunde, also lief jedes Gateway an seiner eigenen Grenze:

| Gateway | Anfragen/s | Latenz p50 / p99 | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.2 | 8.100 | 7,7 / 13,4 ms | 245 µs | 141 + 322 MB |
| Kaeso 0.12.2, Anfrageprotokolle an | 6.422 | 9,5 / 17,7 ms | 303 µs | 279 + 1.168 MB |
| Agentgateway 1.8.1 | 8.073 | 7,9 / 11,5 ms | 244 µs | 57 MB |
| GoModel 0.2.15 | 4.828 | 12,6 / 32,2 ms | 398 µs | 62 MB |
| Bifrost 2.10.0 | 2.335 | 24,1 / 58,9 ms | 852 µs | 635 MB |
| LiteLLM Rust 1.116.0 | 681 | 92,2 / 165,3 ms | 2.922 µs | 130 MB |
| Portkey 1.15.2 | 676 | 90,3 / 141,9 ms | 1.681 µs | 305 MB |
| LiteLLM Python 1.116.0 | 89 | 735,3 / 899,7 ms | 22.434 µs | 2.988 MB |

Die CPU pro Anfrage ist die des Gateways. Kaesos Speicher ist der des Gateways plus der seiner Datenbanken: PostgreSQL und Valkey, mit Anfrageprotokollen auch ClickHouse. Die anderen Gateways liefen ohne Datenbank. Der höchste Speicher ist der höchste Wert der drei Runden. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt die Spanne jeder Runde.

## Zusätzliche Latenz

Zusätzliche Latenz ist die Zeit einer Anfrage durch das Gateway minus die Zeit derselben Anfrage direkt zum Mock. Der Mock antwortet wie ein schneller Anbieter in etwa 22 ms. Jede Zelle zeigt p50 / p99:

| Gateway | 1 Client | 4 Clients | 16 Clients |
| --- | --- | --- | --- |
| Kaeso 0.12.2 | +0,48 / +0,80 ms | +0,32 / +0,91 ms | +0,37 / +1,29 ms |
| Kaeso 0.12.2, Anfrageprotokolle an | +0,46 / +1,81 ms | +0,36 / +1,57 ms | +0,41 / +1,45 ms |
| Agentgateway 1.8.1 | +0,43 / +0,60 ms | +0,28 / +0,88 ms | +0,25 / +0,53 ms |
| GoModel 0.2.15 | +0,60 / +1,44 ms | +0,32 / +1,63 ms | +0,26 / +1,81 ms |
| Bifrost 2.10.0 | +1,03 / +1,55 ms | +0,77 / +2,15 ms | +0,67 / +3,56 ms |
| LiteLLM Rust 1.116.0 | +2,24 / +3,06 ms | +4,12 / +8,17 ms | +6,1 / +17,4 ms |
| Portkey 1.15.2 | +1,86 / +5,06 ms | +1,29 / +8,05 ms | +4,4 / +27,1 ms |
| LiteLLM Python 1.116.0 | +20,6 / +25,0 ms | +25,4 / +53,9 ms | +158 / +210 ms |

Eine Zeile für 64 Clients fehlt. Bei dieser Last teilen sich Mock und Treiber zwei Kerne und kommen nicht über etwa 2.900 Anfragen pro Sekunde. Den direkten Lauf abzuziehen, würde dann die Zeit jedes Gateways zu klein ausweisen; diese Last misst stattdessen die Kapazitätstabelle.

## Streams und Agent-Sitzungen

Der Streaming-Lauf sendet 200 gestreamte Anfragen bei 16 Clients. Die Sitzungsläufe spielen eine aufgezeichnete Claude-Code-Sitzung und eine aufgezeichnete Codex-Sitzung ab, je 30 Turns. Die zusätzliche Zeit einer Sitzung ist ihre Gesamtzeit durch das Gateway minus direkt zum Mock:

| Gateway | Zusätzliche Zeit bis zum ersten Token | Chunk-Abstand p99 | Claude-Code-Sitzung | Codex-Sitzung |
| --- | --- | --- | --- | --- |
| Kaeso 0.12.2 | +0,81 ms | 8,2 ms | +33,3 ms | +45,1 ms |
| Kaeso 0.12.2, Anfrageprotokolle an | +1,03 ms | 8,8 ms | +44,3 ms | +71,1 ms |
| Agentgateway 1.8.1 | +0,35 ms | 8,0 ms | +21,8 ms | +32,8 ms |
| GoModel 0.2.15 | +0,40 ms | 8,2 ms | +65,9 ms | +66,5 ms |
| Bifrost 2.10.0 | +2,32 ms | 8,5 ms | +141,9 ms | +110,2 ms |
| LiteLLM Rust 1.116.0 | +1,80 ms | 39,9 ms | +95,1 ms | +94,8 ms |
| Portkey 1.15.2 | +27,74 ms | 9,8 ms | +97,1 ms | +114,5 ms |
| LiteLLM Python 1.116.0 | +78,92 ms | 37,2 ms | +698,1 ms | +710,0 ms |

Direkt zum Mock liegt der Chunk-Abstand im p99 bei 7,7 bis 8,3 ms. Jede gestreamte Sitzung lieferte durch jedes Gateway gültige Tool-Aufrufe.

## Wo andere Gateways vorn liegen

Aufgeführt ist, was in jeder Runde besser ausfiel als Kaeso ohne Anfrageprotokolle:

- **Erstes Token:** Agentgateway brauchte zusätzlich 0,35 ms und GoModel 0,40 ms, Kaeso 0,81 ms.
- **Latenz unter Volllast:** Der p99 lag bei Agentgateway bei 11,5 ms, bei Kaeso bei 13,4 ms.
- **Eine Anfrage nach der anderen:** Agentgateway brauchte im Median zusätzlich 0,43 ms und im p99 0,60 ms, Kaeso 0,48 und 0,80 ms.
- **Speicher über den ganzen Benchmark:** Agentgateway erreichte 57 MB, GoModel 64 MB, LiteLLM Rust 130 MB und Portkey 305 MB, alle ohne Datenbank. Kaeso erreichte 141 MB, sein PostgreSQL und Valkey belegten weitere 322 MB.

Agentgateway brauchte außerdem im Median mit 4 und 16 Clients und in beiden Agent-Sitzungen weniger Zusatzzeit, GoModel mit 16 Clients. Diese Runden überschneiden sich mit denen von Kaeso.

Mit jeder Anfrage in ClickHouse protokolliert, schaffte Kaeso 21 % weniger Anfragen pro Sekunde als ohne, und seine Datenbanken belegten 1.168 MB. Kaeso prüft bei jeder Anfrage den Schlüssel und [jedes Limit und Budget](../concepts/limits.md), das für sie gilt.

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

Kaeso 0.12.1, 0.10.5 und 0.8.0 liefen im Vergleich jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. Die Tabelle zeigt die Mediane aus drei Runden, beim Speicher die höchste Runde:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.12.2 | 8.100 | 6.422 | +0,48 / +0,32 / +0,37 ms | +1,29 ms | 245 µs | 141 + 322 MB |
| Kaeso 0.12.1 | 8.173 | 6.823 | +0,48 / +0,27 / +0,36 ms | +0,75 ms | 243 µs | 142 + 292 MB |
| Kaeso 0.10.5 | 5.214 | 4.472 | +0,64 / +0,42 / +0,50 ms | +1,69 ms | 379 µs | 153 + 671 MB |
| Kaeso 0.8.0 | 5.564 | 4.661 | +0,62 / +0,45 / +0,47 ms | +1,41 ms | 359 µs | 143 + 570 MB |

Bei Anfragen, CPU und zusätzlicher Zeit überschneiden sich die Runden von 0.12.2 und 0.12.1, dieser Lauf zeigt also keinen Unterschied zwischen ihnen. So wenige Runden klären die großen Abstände zwischen Gateways, aber keine kleinen Schritte zwischen Versionen. Das können die 20 gepaarten Runden besser.

### Frühere Läufe

- **Neben anderen Gateways:** [0.10.5](https://kaeso.app/de/benchmarks/0.10.5), [0.10.4](https://kaeso.app/de/benchmarks/0.10.4), [0.10.3](https://kaeso.app/de/benchmarks/0.10.3), [0.10.2](https://kaeso.app/de/benchmarks/0.10.2), [0.8.0](https://kaeso.app/de/benchmarks/0.8.0), [0.7.9](https://kaeso.app/de/benchmarks/0.7.9), [0.7.5](https://kaeso.app/de/benchmarks/0.7.5), [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0). Sie liefen auf anderen Maschinen desselben Typs.
- **Kaesos Versionen über 20 gepaarte Runden:** [0.11.1](https://kaeso.app/de/benchmarks/0.11.1) und [0.10.7](https://kaeso.app/de/benchmarks/0.10.7).
- **Jedes Release gegen das vorige:** [kaeso.app/benchmarks/releases](https://kaeso.app/de/benchmarks/releases), gemessen mit Kaesos eigenem Benchmark; seine Berichte stehen in [logicplanes/kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks).

Alle bleiben mit ihren Skripten und Rohdaten veröffentlicht.

## Was jedes Gateway tat

Der Lauf hat jedes Gateway aus der eigenen Liste des Benchmarks und die, die dort mit einer lauffähigen Konfiguration vorgeschlagen sind: Agentgateway und GoModel. Alle antworteten im Format Anthropic Messages, gegen denselben Mock:

| Gateway | Einstellungen | Bei jeder Anfrage geprüft | Gespeichert |
| --- | --- | --- | --- |
| Kaeso 0.12.2 | Die Voreinstellungen | Den [API-Schlüssel](../console/api-keys.md) eines Projekts und die Modelle, die das Projekt erlaubt | Nutzung in PostgreSQL; keine Anfrageprotokolle |
| Kaeso 0.12.2, Anfrageprotokolle an | Die Voreinstellungen | Dasselbe | Nutzung in PostgreSQL und jede Anfrage in ClickHouse |
| LiteLLM Rust 1.116.0 | Das Rust-Gateway im Release-Image von LiteLLM, so wie BerriAI es für diesen Benchmark startet | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| Agentgateway 1.8.1 | Die Konfiguration, die sein Betreuer für den Benchmark vorgeschlagen hat, mit `RUST_LOG=warn` | Keinen Schlüssel | Nichts; keine Zeile pro Anfrage |
| GoModel 0.2.15 | Die Einstellungen, die BerriAI für den Benchmark vorgeschlagen hat | Keinen Schlüssel | Nichts; Logging und Nutzungserfassung aus |
| Bifrost 2.10.0 | `GOGC=200` und `GOMEMLIMIT=7200MiB`, wie es seine Docker-Anleitung für den Produktivbetrieb nennt | Keinen Schlüssel | Nichts; Logging und Stores aus |
| Portkey 1.15.2 | Die Voreinstellungen | Keinen Schlüssel | Nichts; Logging aus |
| LiteLLM Python 1.116.0 | Zwei Worker, wie es LiteLLMs Anleitung für eine einzelne Maschine nennt | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |

- **Zwei Worker für LiteLLM Python:** einer pro Kern. In früheren Läufen war es einer.
- **Zwei Einstellungen probiert:** Bifrost und Agentgateway wurden vor dem Lauf mit je zwei Einstellungen gemessen und liefen mit der schnelleren. Die Zahlen der anderen stehen in den Rohdaten.

## Wie es lief

- **Maschine:** eine DigitalOcean CPU-Optimized c-4 mit 4 dedizierten vCPUs (Intel Xeon Platinum 8168, 2,7 GHz), 8 GB Speicher, Ubuntu 24.04 und Docker, in London, am 30. Dezember 2026. Vor dem Lauf wurden ihre geplanten Jobs, Paket-Updates, snapd und die Agents des Anbieters abgeschaltet, ebenso Transparent Huge Pages und das Auslagern.
- **Kerne:** Jedes Gateway lief in Docker im Host-Netzwerk, fest auf zwei Kernen. Mock, Lasttreiber und Kaesos Datenbanken liefen auf den anderen beiden.
- **Benchmark:** `BerriAI/ai-gateway-bench` bei `44365ca`, Mock-Anbieter und Treiber unverändert: `load-probe` für Anfragen, `run_http_bench.py` für Streams und `session_runner.py` für Sitzungen.
- **Mock-Anbieter:** das erste Token nach 20 ms, dann 40 Tokens im Abstand von 5 ms. Im Kapazitätslauf antwortet er sofort.
- **Last:** 1, 4, 16 und 64 Clients mit 1.000, 2.000, 4.000 und 16.000 Anfragen pro Runde.
- **Runden:** drei. Fünf waren für den Fall geplant, dass die Anfragen pro Sekunde eines Gateways um mehr als ein Zehntel streuen; die größte Streuung war 8,4 %. Jede Runde nahm die Gateways in neuer zufälliger Reihenfolge. Jedes Gateway wurde direkt nach einem direkten Lauf derselben Form gemessen.
- **CPU und Speicher:** jeder Prozess im Container des Gateways, viermal pro Sekunde gelesen, und ebenso seine Datenbanken.

Die Images liefen mit diesen Digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.12.2@sha256:54504ec67259df725f51440547fa09bab63948c8249f9ba7171cffb46c78c20f
ghcr.io/logicplanes/kaeso-gateway:0.12.1@sha256:dc1f34bd834fa5aa0b93bcf2f4c8d7c80e5680c07f1a54440b0621decedaf3d1
ghcr.io/logicplanes/kaeso-gateway:0.10.5@sha256:e6675a2bf4be4a590524be3c9efdaa4b19ec06ac0122dfe023c30e06fed8d3c6
ghcr.io/logicplanes/kaeso-gateway:0.8.0@sha256:978b1dd6444585c09cee954cf700dd596bc0d11bf60a1d2a3407b993b5046709
ghcr.io/berriai/litellm:v1.116.0@sha256:3da50b8ad7c69c7188b1da1bde3c42f0b60d87abdf4d931a374e916dfc041c31
maximhq/bifrost:v2.10.0@sha256:b10c0e416b5f893f12e9349bd6468cb9e98fd9c2ca24fdeaa1799c6c117b47fc
enterpilot/gomodel:0.2.15@sha256:bc3b605990d66b1e07045554614d628e7cb3abc4e2033944ef6061baeeecbf45
ghcr.io/agentgateway/agentgateway:v1.8.1@sha256:d6298255637ec9712b02287d7eb097dc419dd2093b0946567714b51838b9b695
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust liegt jetzt im Release-Image von LiteLLM, daher wurde nichts aus dem Quellcode gebaut. Frühere Läufe hatten es aus `main` gebaut.

> [!IMPORTANT]
> Der Autor von Kaeso hat diesen Benchmark auf einer Maschine gemessen. BerriAI nennt seine eigenen veröffentlichten Ergebnisse Single-Host und vom Anbieter gemessen; das gilt hier genauso. Messen Sie selbst nach, bevor Sie sich darauf verlassen.

## Selbst messen

Nehmen Sie eine frische Ubuntu-24.04-Maschine mit vier Kernen, auf die Sie verzichten können, und arbeiten Sie als root. Das Setup installiert Docker, baut den Benchmark beim selben Commit und lädt jedes Image über seinen Digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.12.2/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
bash kaeso-gateway-bench/measure.sh
```

Das dauert etwa 2,2 Stunden; Tabellen und Rohdaten landen in `/root/download`. Jede Kaeso-Version ist ein eigenes Gateway, `kaeso-0.12.2`, `kaeso-logs-0.12.2` und so weiter; nennen Sie Gateways nach `run.py`, um nur diese zu messen. Absolute Zahlen ändern sich von Maschine zu Maschine; vergleichen Sie Gateways aus demselben Lauf.

## Nächste Schritte

- [Anforderungen](requirements.md): Bemessen Sie den Server für den Verkehr, den Sie erwarten.
- [Mehrere Gateways](scaling.md): Betreiben Sie weitere Gateways, wenn eines nicht reicht.
- [Gateway-Benchmark](../development/benchmark.md): Messen Sie Kaeso allein mit Streams, Abbrüchen und langsamen Apps.
