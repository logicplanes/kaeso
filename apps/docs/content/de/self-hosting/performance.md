---
title: Leistung
description: Sehen Sie, wie viel Zeit, CPU und Speicher Kaeso neben LiteLLM, Bifrost und Portkey in BerriAIs Benchmark hinzufügt.
order: 17
---

Kaeso 0.7.5 lief in [ai-gateway-bench](https://github.com/BerriAI/ai-gateway-bench), dem Benchmark von BerriAI, der Firma hinter LiteLLM. LiteLLM, Bifrost und Portkey liefen daneben auf derselben Maschine, ebenso jede frühere 0.7-Version von Kaeso. Nutzen Sie die Zahlen, um einen Server zu bemessen und Kaeso mit dem Gateway zu vergleichen, das Sie heute betreiben. [kaeso.app/benchmarks](https://kaeso.app/de/benchmarks) zeigt sie als Diagramme und behält jeden Lauf, jeweils mit seinen Skripten und Rohdaten.

Jede Zahl ist der Median aus drei Runden. Der Mock-Anbieter des Benchmarks steht für den Modellanbieter, daher zeigen die Zahlen die Kosten des Gateways selbst, nicht die eines Modells.

## Kapazität

Diese Zahlen stammen von 64 Clients gegen einen Mock, der sofort antwortet, jedes Gateway auf denselben zwei dedizierten Kernen. Derselbe Treiber schaffte direkt zum Mock etwa 24.700 Anfragen pro Sekunde, also lief jedes Gateway an seiner eigenen Grenze:

| Gateway | Anfragen/s | Latenz p50 / p99 | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- |
| Kaeso 0.7.5 | 4.631 | 13,6 / 22,4 ms | 430 µs | 124 + 568 MB |
| Kaeso 0.7.5, Anfrageprotokolle an | 3.866 | 16,2 / 29,1 ms | 514 µs | 192 + 1.535 MB |
| LiteLLM Rust, main bei `3ce4332` | 689 | 91,3 / 164,5 ms | 2.885 µs | 118 MB |
| Bifrost 2.8.0 | 2.125 | 27,4 / 65,8 ms | 935 µs | 443 MB |
| Portkey 1.15.2 | 648 | 96,4 / 152,6 ms | 1.753 µs | 288 MB |
| LiteLLM Python 1.112.1 | 45 | 1.415,9 / 1.568,6 ms | 22.411 µs | 1.177 MB |

Die CPU pro Anfrage ist die des Gateways. Kaesos Speicher ist der des Gateways plus der seiner Datenbanken: PostgreSQL und Valkey, mit Anfrageprotokollen auch ClickHouse. Die anderen Gateways liefen ohne Datenbank. [kaeso.app/benchmarks](https://kaeso.app/benchmarks) zeigt die Spanne jeder Runde.

## Zusätzliche Latenz

Zusätzliche Latenz ist die Zeit einer Anfrage durch das Gateway minus die Zeit derselben Anfrage direkt zum Mock. Der Mock antwortet wie ein schneller Anbieter in etwa 22 ms. Jede Zelle zeigt p50 / p99:

| Gateway | 1 Client | 4 Clients | 16 Clients |
| --- | --- | --- | --- |
| Kaeso 0.7.5 | +0,81 / +2,15 ms | +0,64 / +1,40 ms | +0,53 / +1,64 ms |
| Kaeso 0.7.5, Anfrageprotokolle an | +0,76 / +2,69 ms | +0,70 / +2,65 ms | +0,52 / +1,77 ms |
| LiteLLM Rust, main bei `3ce4332` | +2,26 / +2,95 ms | +4,08 / +8,13 ms | +6,7 / +19,3 ms |
| Bifrost 2.8.0 | +1,12 / +1,77 ms | +0,88 / +2,35 ms | +0,70 / +3,57 ms |
| Portkey 1.15.2 | +2,22 / +5,62 ms | +1,32 / +8,86 ms | +4,7 / +29,1 ms |
| LiteLLM Python 1.112.1 | +23,1 / +28,5 ms | +70,2 / +91,7 ms | +314 / +355 ms |

Eine Zeile für 64 Clients fehlt. Bei dieser Last teilen sich Mock und Treiber zwei Kerne und kommen nicht über etwa 2.900 Anfragen pro Sekunde. Den direkten Lauf abzuziehen, würde dann die Zeit jedes Gateways zu klein ausweisen; diese Last misst stattdessen die Kapazitätstabelle.

## Streams und Agent-Sitzungen

Der Streaming-Lauf sendet 200 gestreamte Anfragen bei 16 Clients. Die Sitzungsläufe spielen eine aufgezeichnete Claude-Code-Sitzung und eine aufgezeichnete Codex-Sitzung ab, je 30 Turns. Die zusätzliche Zeit einer Sitzung ist ihre Gesamtzeit durch das Gateway minus direkt zum Mock:

| Gateway | Zusätzliche Zeit bis zum ersten Token | Chunk-Abstand p99 | Claude-Code-Sitzung | Codex-Sitzung |
| --- | --- | --- | --- | --- |
| Kaeso 0.7.5 | +1,10 ms | 8,2 ms | +55,2 ms | +51,5 ms |
| Kaeso 0.7.5, Anfrageprotokolle an | +1,29 ms | 9,0 ms | +73,3 ms | +88,2 ms |
| LiteLLM Rust, main bei `3ce4332` | +1,87 ms | 39,9 ms | +86,5 ms | +100,6 ms |
| Bifrost 2.8.0 | +2,65 ms | 8,7 ms | +163,4 ms | +103,2 ms |
| Portkey 1.15.2 | +27,79 ms | 9,4 ms | +115,4 ms | +122,2 ms |
| LiteLLM Python 1.112.1 | +516,24 ms | 62,2 ms | +729,6 ms | +755,0 ms |

Direkt zum Mock liegt der Chunk-Abstand bei 8,0 ms im p99. In den früheren Läufen sendete Bifrost 2.6.0 ein Ereignis, bevor der Anbieter antwortete, und der Benchmark zählte das als erstes Token; mit 2.8.0 ist seine Zeit bis zum ersten Token vergleichbar. Jede gestreamte Sitzung lieferte durch jedes Gateway gültige Tool-Aufrufe.

## Wo andere Gateways vorn liegen

- **Speicher:** LiteLLM Rust kam nie über 118 MB und braucht keine Datenbank. Kaeso erreichte 187 MB, und seine PostgreSQL und Valkey belegten weitere 568 MB.
- **Anfrageprotokolle:** Mit jeder Anfrage in ClickHouse schaffte Kaeso 17 % weniger Anfragen pro Sekunde, und seine Datenbanken belegten 1.535 MB.

## Jede 0.7-Version auf einer Maschine

Kaeso 0.7.0, 0.7.1, 0.7.2, 0.7.3, 0.7.4 und 0.7.5 liefen in diesem Lauf jeweils als eigenes Gateway, in denselben gemischten Runden wie die anderen Gateways. So vergleichen sich die Versionen Zahl für Zahl, ohne die Maschine oder die Stunde dazwischen. Ein Schritt zählt nur, wo sich die Runden zweier Versionen nicht überschneiden, und ein einmal gemessener Wert wie CPU oder höchster Speicher nur, wo er sich um mehr als ein Zehntel bewegte:

| Version | Anfragen/s | Mit Anfrageprotokollen | Zusätzlich p50, 1 / 4 / 16 Clients | Zusätzlich p99, 16 Clients | CPU pro Anfrage | Höchster Speicher |
| --- | --- | --- | --- | --- | --- | --- |
| Kaeso 0.7.5 | 4.631 | 3.866 | +0,81 / +0,64 / +0,53 ms | +1,64 ms | 430 µs | 124 + 568 MB |
| Kaeso 0.7.4 | 4.839 | 4.176 | +0,68 / +0,47 / +0,42 ms | +1,16 ms | 413 µs | 158 + 589 MB |
| Kaeso 0.7.3 | 5.471 | 4.511 | +0,72 / +0,47 / +0,49 ms | +1,26 ms | 364 µs | 99 + 560 MB |
| Kaeso 0.7.2 | 4.997 | 4.191 | +0,68 / +0,50 / +0,53 ms | +1,27 ms | 399 µs | 103 + 564 MB |
| Kaeso 0.7.1 | 4.895 | 4.100 | +0,77 / +0,57 / +0,51 ms | +1,26 ms | 408 µs | 110 + 584 MB |
| Kaeso 0.7.0 | 4.950 | 4.050 | +0,68 / +0,48 / +0,48 ms | +1,35 ms | 404 µs | 149 + 287 MB |

- **0.7.4 zu 0.7.5:** 4 % weniger Anfragen pro Sekunde, mit Anfrageprotokollen 7 % weniger, und ein höherer Median bei 1 und 4 Clients (+0,81 gegen +0,68 ms und +0,64 gegen +0,47 ms); der höchste Speicher unter Volllast sank von 158 auf 124 MB. Die Ursache ist zum Teil bekannt: 0.7.5 bringt das Warten zurück, das 0.7.4 weggelassen hatte ([#1521](https://github.com/logicplanes/kaeso/pull/1521)), aber sein neunter Release Candidate fügte dem Weg jeder Anfrage Arbeit hinzu: Kosten in Antworten, erlaubte Netzwerke, Limits der Organisation und Guardrails auf jedem Endpunkt. Eine zweite c-4 mit einem neueren Xeon (Platinum 8358) maß 0.7.4, jeden Release Candidate von 0.7.5 und 0.7.5 in drei gemischten Runden: Der Candidate mit [#1521](https://github.com/logicplanes/kaeso/pull/1521) schaffte etwa ein Siebtel mehr als 0.7.4, der neunte gab etwa ein Fünftel wieder ab, und 0.7.5 schaffte dort trotzdem 7 % mehr als 0.7.4, ohne höheren Median bei einem Client. Kosten in Antworten abzuschalten änderte die Kapazität von 0.7.5 nicht über die Runden hinaus; welche der anderen Änderungen des neunten Candidates am meisten kostet, ist noch nicht gemessen. Beide Messungen liegen bei den Rohdaten des Laufs.
- **0.7.3 zu 0.7.4:** 12 % weniger Anfragen pro Sekunde, mit Anfrageprotokollen 7 % weniger, 13 % mehr CPU pro Anfrage und mehr höchster Speicher unter Volllast, 158 statt 99 MB. Die Ursache ist bekannt: 0.7.4 ließ ein Warten am Ende jeder Antwort weg, das die CPU pro Anfrage unter Last niedriger gehalten hatte, und [#1521](https://github.com/logicplanes/kaeso/pull/1521) brachte es mit 0.7.5 zurück.
- **0.7.2 zu 0.7.3:** mehr Anfragen pro Sekunde, mit und ohne Anfrageprotokolle, und weniger höchster Speicher mit Anfrageprotokollen, 171 statt 191 MB.
- **0.7.1 zu 0.7.2:** ein kürzerer Chunk-Abstand im p99 (8,3 gegen 8,6 ms) und weniger höchster Speicher mit Anfrageprotokollen, 191 statt 485 MB.
- **0.7.0 zu 0.7.1:** Der höchste Speicher der Datenbanken verdoppelte sich, von 287 auf 584 MB, und blieb dort in jeder späteren Version. Die 7 % weniger Anfragen pro Sekunde, die der 0.7.4-Lauf für diesen Schritt maß, wiederholten sich auf dieser Maschine nicht.

Die Runden zeigen nicht die Ursache einer Änderung; wo sie bekannt ist, nennt sie ihr Schritt. Die früheren Läufe, [0.7.4](https://kaeso.app/de/benchmarks/0.7.4), [0.7.3](https://kaeso.app/de/benchmarks/0.7.3), [0.7.2](https://kaeso.app/de/benchmarks/0.7.2) und [0.7.0](https://kaeso.app/de/benchmarks/0.7.0), liefen auf anderen Maschinen desselben Typs und bleiben mit ihren Skripten und Rohdaten veröffentlicht.

## Was jedes Gateway tat

Jedes Gateway lief so, wie sein Projekt es ausliefert, gegen den Mock im Format Anthropic Messages:

| Gateway | Bei jeder Anfrage geprüft | Gespeichert |
| --- | --- | --- |
| Kaeso 0.7.5 | Den [API-Schlüssel](../console/api-keys.md) eines Projekts und die Modelle, die das Projekt erlaubt | Nutzung in PostgreSQL; keine Anfrageprotokolle |
| Kaeso 0.7.5, Anfrageprotokolle an | Dasselbe | Nutzung in PostgreSQL und jede Anfrage in ClickHouse |
| LiteLLM Rust, `main` bei `3ce4332`, unveröffentlicht | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| LiteLLM Python 1.112.1 | Einen Master-Schlüssel aus seiner Konfiguration | Nichts; keine Datenbank |
| Bifrost 2.8.0 | Keinen Schlüssel | Nichts; Logging und Stores aus |
| Portkey 1.15.2 | Keinen Schlüssel | Nichts; Logging aus |

## Wie es lief

- **Maschine:** eine DigitalOcean CPU-Optimized c-4 mit 4 dedizierten vCPUs (Intel Xeon Platinum 8168, 2,7 GHz), 8 GB Speicher, Ubuntu 24.04 und Docker, in Amsterdam, am 4. Dezember 2026; in New York, wo die früheren Läufe liefen, wurde c-4 an diesem Abend nicht mehr angeboten. Vor dem Lauf wurden ihre geplanten Jobs, Paket-Updates, snapd und die Agents des Anbieters abgeschaltet, ebenso Transparent Huge Pages und das Auslagern. Derselbe Treiber schaffte dort direkt zum Mock etwa 24.700 Anfragen pro Sekunde, wo die Maschinen der Läufe von 0.7.0 und 0.7.2 etwa 28.000 schafften; deshalb liegen die Zahlen jedes Gateways niedriger als in diesen Läufen.
- **Kerne:** Jedes Gateway lief in Docker im Host-Netzwerk, fest auf zwei Kernen. Mock, Lasttreiber und Kaesos Datenbanken liefen auf den anderen beiden.
- **Benchmark:** `BerriAI/ai-gateway-bench` bei `44365ca`, Mock-Anbieter und Treiber unverändert: `load-probe` für Anfragen, `run_http_bench.py` für Streams und `session_runner.py` für Sitzungen.
- **Mock-Anbieter:** das erste Token nach 20 ms, dann 40 Tokens im Abstand von 5 ms. Im Kapazitätslauf antwortet er sofort.
- **Last:** 1, 4, 16 und 64 Clients mit 1.000, 2.000, 4.000 und 16.000 Anfragen pro Runde.
- **Runden:** drei, die Gateways in jeder Runde neu zufällig geordnet. Jedes Gateway wurde direkt nach einem direkten Lauf derselben Form gemessen.
- **CPU und Speicher:** jeder Prozess im Container des Gateways, viermal pro Sekunde gelesen, und ebenso seine Datenbanken.

Die Images liefen mit diesen Digests:

```text
ghcr.io/logicplanes/kaeso-gateway:0.7.5@sha256:e20ac3cd48a72f6b127535690a7b2e397f69994ab7ef0166b5f2b29c766c5408
ghcr.io/logicplanes/kaeso-gateway:0.7.4@sha256:25fa94e10da01773b0823398ba72c2e1faec3521f73ea9725db877b615be83b3
ghcr.io/logicplanes/kaeso-gateway:0.7.3@sha256:e070906766362fc298babb51d2d0ee9a60deb07cbf30aac2e408f6d193f91553
ghcr.io/logicplanes/kaeso-gateway:0.7.2@sha256:7db4ee52773bc546746fb5e3d513457929d1782fdb89795f7b9c9f406a94ae79
ghcr.io/logicplanes/kaeso-gateway:0.7.1@sha256:42f7e818b43e9422a432747a9841df8952819de4c8e557f5dae8216f76409e7e
ghcr.io/logicplanes/kaeso-gateway:0.7.0@sha256:3d32fd7827417e49475b4ac9ad7d25f7daed28f02fa489ef4077ff501faaae1a
ghcr.io/berriai/litellm:v1.112.1@sha256:2a7674629d3fe9307c7906a2d72488de6a875e27228fbe0332756753ec4d24b2
maximhq/bifrost:v2.8.0@sha256:0aabbad1f76822d03071470fc1fdd05957392f5568080b74410f5a852123afc5
portkeyai/gateway:1.15.2@sha256:97f094d9c8a764cbfaa2a7138c0017b247ca923bb06db1b4c13b7f8a33b5200d
```

LiteLLM Rust hat noch kein veröffentlichtes Image. Es wurde aus `BerriAI/litellm` bei `3ce4332`, dem neuesten Commit von `main`, mit `rust:1.98.0` gebaut. In einer Nebenmessung auf derselben Maschine schaffte `d4e8f96`, der Commit der früheren Läufe, etwa 2.100 Anfragen pro Sekunde gegenüber seinen 689; der größte Teil seines Abstands zu Kaeso in diesem Lauf kommt also aus LiteLLMs eigener Änderung. Die Nebenmessung liegt bei den Rohdaten.

> [!IMPORTANT]
> Der Autor von Kaeso hat diesen Benchmark auf einer Maschine gemessen. BerriAI nennt seine eigenen veröffentlichten Ergebnisse Single-Host und vom Anbieter gemessen; das gilt hier genauso. Messen Sie selbst nach, bevor Sie sich darauf verlassen.

## Selbst messen

Nehmen Sie eine frische Ubuntu-24.04-Maschine mit vier Kernen und arbeiten Sie als root. Das Setup installiert Docker, baut den Benchmark und LiteLLM Rust bei denselben Commits und lädt jedes Image über seinen Digest:

```bash
curl -fsSLO https://kaeso.app/benchmarks/runs/0.7.5/harness.tar.gz
tar -xzf harness.tar.gz
bash kaeso-gateway-bench/setup.sh
cd /root
ai-gateway-bench/.venv/bin/python run.py
ai-gateway-bench/.venv/bin/python run_capacity.py
```

Drei Runden aller Gateways dauern etwa zweieinviertel Stunden, der Kapazitätslauf weitere 25 Minuten. Die Ergebnisse landen in `/root/out` und `/root/cap`. Jede Kaeso-Version ist ein eigenes Gateway, `kaeso-0.7.5`, `kaeso-logs-0.7.5` und so weiter; nennen Sie Gateways nach `run.py`, um nur diese zu messen. Absolute Zahlen ändern sich von Maschine zu Maschine; vergleichen Sie Gateways aus demselben Lauf.

## Nächste Schritte

- [Anforderungen](requirements.md): Bemessen Sie den Server für den Verkehr, den Sie erwarten.
- [Mehrere Gateways](scaling.md): Betreiben Sie weitere Gateways, wenn eines nicht reicht.
- [Gateway-Benchmark](../development/benchmark.md): Messen Sie Kaeso allein mit Streams, Abbrüchen und langsamen Apps.
