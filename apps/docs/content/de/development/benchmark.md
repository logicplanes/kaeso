---
title: Gateway-Benchmark
description: Messen Sie die Zeit und den Speicher, die Kaeso bei Streams, Abbrüchen und langsamen Apps hinzufügt, und lesen Sie jede Zahl richtig.
order: 5
---

Der Benchmark betreibt das ganze Gateway zwischen echten Clients und dem Mock-Anbieter, sodass jede Zahl allein Kaeso misst. Starten Sie den [Entwicklungs-Stack](stack.md) und führen Sie dann jedes Szenario in voller Größe aus:

```bash
cargo run --release -p kaeso-bench
```

Er gibt eine Tabelle aus und schreibt `target/bench/report.md`, `target/bench/report.json` und das Log des Gateways, `target/bench/gateway.log`.

## Funktionsweise

Der Benchmark legt frische Datenbanken auf dem Entwicklungs-Stack an, startet den Mock-Anbieter aus `kaeso-testkit` und das Gateway in einem eigenen Prozess. Die Clients und der Mock-Anbieter teilen sich den Prozess des Benchmarks. Jede Anfrage läuft auf beiden Seiten des Gateways über echte Sockets:

```mermaid
flowchart TD
  accTitle: Die Prozesse des Benchmarks
  accDescr: Die Clients senden Anfragen über TCP an das Gateway, das in einem eigenen Prozess mit den Entwicklungsdatenbanken läuft und den Mock-Anbieter über TCP aufruft. Die Clients und der Mock-Anbieter laufen im Prozess des Benchmarks.
  clients[Clients]:::outside -- TCP --> gateway[Gateway-Prozess<br>kaeso-bench gateway]:::accent
  gateway -- TCP --> mock[Mock-Anbieter]:::outside
  gateway --> data[(PostgreSQL<br>ClickHouse<br>Valkey)]
```

- **Das Gateway** läuft wie bei `kaeso-instance serve`, mit demselben Router, derselben Verbindungsverwaltung, denselben Limits, Anfrageprotokollen und Metriken. Vor jedem Szenario bekommt es einen frischen Prozess, und 50 Anfragen und 8 Streams wärmen es auf.
- **Der Anfrageweg** ist der, den die meisten Apps nehmen: Die Clients rufen `POST /v1/chat/completions` im Format OpenAI Chat Completions für `gpt-6-luna` auf. Kaeso übersetzt jede Anfrage für den Mock in das Format OpenAI Responses und jede Antwort zurück.
- **Der Mock-Anbieter** schreibt den ersten Chunk einer Antwort sofort und die weiteren in einem festen Abstand, standardmäßig 100 ms. Bei vier Tokens pro Chunk sind das 40 Tokens pro Sekunde und Stream.
- **Die Clients** öffnen eine Verbindung pro Stream, höchstens 100 auf einmal. Sie schließen Verbindungen mit einem Reset, damit ein Lauf mit Tausenden Streams die lokalen Ports nicht aufbraucht.

## Ausführen

Diese Optionen wählen die Szenarien und ihre Größen; ohne sie gelten alle Szenarien und Standardwerte:

| Option | Standard | Legt fest |
| --- | --- | --- |
| `--scenarios` | Alle | Die Szenarien, durch Kommas getrennt: `baseline`, `streams`, `cancellation`, `slow-clients`, `mixed`, `portal`, `agent`, `masking` |
| `--baseline-requests`, `--baseline-concurrency` | 20.000, 64 | Nicht gestreamte Anfragen der Baseline und die Verbindungen, über die sie laufen |
| `--streams` | 100, 1.000, 2.500, 5.000 | Anzahlen gleichzeitiger Streams, je ein Lauf |
| `--gap-ms`, `--chunks` | 100, 100 | Der Abstand des Mocks zwischen zwei Chunks und die Chunks eines Streams |
| `--cancel-streams`, `--cancel-share` | 1.000, 0,3 | Streams im Abbruch-Szenario und der Anteil, der die Verbindung trennt |
| `--slow-streams`, `--slow-share` | 1.000, 0,1 | Streams im Szenario mit langsamen Clients und der Anteil, der langsam liest |
| `--slow-read-every-ms` | Nie | Wie oft ein langsamer Client nach seinem ersten Chunk liest |
| `--idle-timeout-ms` | 5.000 | `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` des Gateways |
| `--mixed-streams` | 1.000 | Streams im gemischten Szenario |
| `--opening` | 100 | Streams, die die Clients gleichzeitig öffnen |
| `--agent-requests`, `--agent-paced-requests`, `--agent-every-ms` | 300, 300, 250 | Streams direkt nacheinander und im Takt im Agenten-Szenario und die Millisekunden von einem getakteten Stream zum nächsten |
| `--agent-paused-requests`, `--agent-pause-ms` | 15, 31.000 | Streams, die das Agenten-Szenario jeweils nach einer Pause sendet, und diese Pause in Millisekunden |
| `--gateway` | Das eingebaute Gateway | Ein gebautes `kaeso-instance`, das stattdessen gemessen wird; `--gateway-commit` und `--gateway-profile` sagen im Bericht, woraus es gebaut wurde |
| `--smoke` | Aus | Kleine Größen, wie CI sie ausführt |
| `--out` | `target/bench` | Wohin die Berichte und das Log kommen |

Um zum Beispiel 2.000 Streams mit einem Chunk alle 10 ms zu messen:

```bash
cargo run --release -p kaeso-bench -- \
  --scenarios streams --streams 2000 --gap-ms 10
```

Jeder Stream belegt einen Socket im Client, zwei im Gateway und einen im Mock. Erhöhen Sie das Limit offener Dateien, bevor Sie 5.000 Streams ausführen:

```bash
ulimit -n 65536
```

Um statt des eingebauten ein schon gebautes Gateway zu messen, etwa das Programm aus dem Image eines Releases, nennen Sie es mit `--gateway`. `--no-default-features` lässt das eingebaute dann weg, was den Build stark verkürzt:

```bash
cargo run --release -p kaeso-bench --no-default-features -- \
  --gateway ./kaeso-instance
```

## Szenarien

Jedes Szenario beginnt mit einem frischen Gateway:

- **Baseline.** Die Clients senden nicht gestreamte Anfragen, so schnell das Gateway sie beantwortet, danach dieselben Anfragen direkt an den Mock.
- **Gleichzeitige Streams.** Die Clients öffnen jede Anzahl Streams, lesen jeden Chunk und schließen. Sobald alle offen sind und bis der erste endet, öffnen sich daneben einzelne kurze Streams, einer alle 20 ms. Dieselben Streams laufen auch gegen den Mock-Anbieter allein, ohne Kaeso.
- **Abbrüche.** Ein Anteil der Streams trennt die Verbindung an einer Stelle zwischen einem Fünftel und vier Fünfteln des Streams. Ihre Mock-Streams enden nie von selbst, sodass jeder Abbruch eine Anfrage beim Anbieter zu schließen hat. Die anderen lesen bis zum Ende.
- **Langsame Clients.** Ein Anteil der Clients liest den ersten Chunk und hört dann auf, mit einem kleinen Empfangspuffer, während der Mock ohne Ende jede Millisekunde ein Text-Delta von 4 KiB schreibt. Sie nutzen ein zweites Projekt, das keine Inhalte protokolliert, sodass der Speicher des Gateways zeigt, was es für sie puffert, und nicht die Antwort, die es für das Protokoll behält. Die anderen lesen normal.
- **Gemischt.** Streams, Abbrüche und langsame Clients zugleich, neben nicht gestreamten Anfragen, so schnell das Gateway sie beantwortet.
- **MCP-Portal.** Nach 50 Aufwärmaufrufen rufen die Clients 10 Sekunden lang über 8 Verbindungen (mit `--smoke` 1 Sekunde über 2) ein lesendes Tool des Mock-MCP-Servers über das [MCP-Portal](../concepts/mcp-portal.md) eines Projekts auf. Es meldet Aufrufe pro Sekunde, Kaesos Zeit, die des MCP-Servers und die CPU des Gateways pro Aufruf.
- **Agenten-Sitzung.** Ein Client sendet die Streams der Sitzung eines Coding-Agenten, einen nach dem anderen über eine Verbindung. Jede Anfrage hat etwa 50 KB im Format Anthropic Messages: einen System-Prompt, 24 Tool-Definitionen mit ihren Schemas und ein Gespräch aus Tool-Aufrufen und ihren Ergebnissen. Sie verlangt einen Alias, dessen Route einen Schritt hat, das OpenAI-Responses-Modell des Mocks, in einem Projekt, das Inhalte protokolliert. Die Streams laufen zuerst direkt nacheinander, dann einer alle 250 ms über mehr als die 30 Sekunden, nach denen Kaeso die Einstellungen eines Projekts neu lädt, dann jeder nach einer Pause, die länger ist. Zuletzt kommt eine späte Runde einer Codex-Sitzung, direkt nacheinander: etwa 3 MB im Format OpenAI Responses, mit Anweisungen, 24 Tools und 600 Runden aus Reasoning, einem Funktionsaufruf und seiner Ausgabe, für das Anthropic-Messages-Modell des Mocks.
- **Eingebaute Regeln.** Die [eingebauten Regeln der Guardrails](../console/guardrails.md#eingebaute-regeln), jeder Detektor auf Maskieren, maskieren etwa 16 MiB (mit `--smoke` 1 MiB) agentenartigen Text mit einer E-Mail-Adresse, einer Telefonnummer, einem Schlüssel und einer IP-Adresse in jeder Zeile. Dieselbe Anfrage geht je dreimal durch ein Projekt mit den Regeln und durch eines ohne. Der Unterschied zwischen den Medianen von Kaesos eigener Zeit ist das, was die Regeln brauchen, angegeben als Zeit und in MiB pro Sekunde. Jeder Wert muss den Mock-Anbieter als Platzhalter erreichen.

## Zahlen lesen

Jede Zeit erscheint als Perzentile über alle Anfragen oder Chunks eines Laufs:

| Zahl | Bedeutet |
| --- | --- |
| Requests/s | Nicht gestreamte Anfragen, die das Gateway pro Sekunde beantwortet hat, die Zeit des Mocks eingeschlossen |
| Overhead | Die eigene Zeit von Kaeso, bevor es den Anbieter aufrief, aus dem Eintrag `kaeso` des [Headers `server-timing`](../api/replies.md#antwort-header). Sie beginnt, wenn die Anfrage den Handler von Kaeso erreicht, und lässt die Zeit aus, die der Client zum Senden des Bodys brauchte |
| Added latency | Ein Perzentil der Zeit des Clients für eine nicht gestreamte Anfrage über Kaeso, minus dasselbe Perzentil für dieselben Anfragen über ebenso viele Verbindungen direkt an den Mock. Das fügt der Aufruf eines Anbieters über Kaeso hinzu, die zusätzliche Verbindung eingeschlossen |
| Latency | Die Zeit des Clients für eine ganze nicht gestreamte Anfrage |
| Gateway CPU per request | Die CPU-Zeit, User und System, die der Gateway-Prozess während der Baseline verbraucht hat, geteilt durch ihre Anfragen, seine Hintergrundarbeit eingeschlossen. Das kostet jede Anfrage den Rechner, auf dem Kaeso läuft, ohne die Clients und den Mock |
| Added time to first byte | Die Zeit des Clients bis zum ersten Chunk minus die Zeit des Anbieters bis zur Antwort, den Eintrag `upstream` von `server-timing`. Sie enthält den Overhead, die Arbeit von Kaeso am ersten Chunk und die zusätzliche Verbindung. **All open** gilt für die einzelnen Streams, die sich öffnen, während alle anderen offen sind: So lange wartet ein neuer Stream an einem Gateway, das so viele bedient. **Opening** gilt für die Streams selbst, die sich alle auf einmal öffnen: Sie warten vor allem aufeinander, auf die Clients und auf den Mock, während die Maschine einen Moment lang ausgelastet ist. Der Wert schwankt deshalb stark von Lauf zu Lauf |
| Machine busy, all open | Der Anteil der CPU-Zeit der Maschine, in dem sie beschäftigt war, von dem Moment, in dem alle Streams offen waren, bis der erste endete, mit den Clients, dem Mock und den Datenbanken. Nahe 100 % wartet Arbeit auf einen Prozessor, und Added time to first byte zeigt, wie lange. Nur Linux gibt den Wert an |
| Gateway CPU per stream | Die CPU-Zeit, die der Gateway-Prozess während des Laufs mit einer Anzahl Streams verbraucht hat, geteilt durch diese Streams. Die einzelnen neuen Streams daneben sind darin enthalten, der Wert ist deshalb bei wenigen Streams höher |
| Added chunk gap | Ein Perzentil der Abstände zwischen den Lesevorgängen des Clients über Kaeso, minus dasselbe Perzentil mit dem Mock allein. Werte um null bedeuten, dass Kaeso zwischen Chunks keine Verzögerung hinzufügt |
| Gateway memory | Der residente Speicher des Gateway-Prozesses, vom Betriebssystem gelesen: nach dem Aufwärmen, am Höchststand und als die meisten Streams offen waren |
| Per open stream | Der Speicher mit den meisten offenen Streams, minus der Speicher nach dem Aufwärmen, geteilt durch die dann offenen Streams |
| Disconnect to upstream closed | Vom Reset eines Clients, bis der Mock-Anbieter seinen Stream geschlossen sieht |
| Ended after the last read | Vom letzten Lesen eines langsamen Clients, bis der Mock-Anbieter seinen Stream geschlossen sieht. Das ist das Leerlauf-Zeitlimit plus der Moment, den der Mock braucht, um die Sockets und die Warteschlange von Kaeso zu füllen |
| Logged as client_stalled | Hängende Streams, gezählt von `kaeso_stream_failures_total{kind="client_stalled"}` |
| Growth per stream | Der Speicher am Höchststand minus der Speicher nach dem Aufwärmen, geteilt durch die Streams des Szenarios |
| Left open | Streams, die der Mock-Anbieter nach dem Szenario noch offen hatte |

Die Agenten-Sitzung berichtet den Overhead ihrer drei Arten zu senden getrennt, und die späte Runde in einer eigenen Tabelle. Deren Overhead ist vor allem das Dekodieren der Responses-Anfrage und ihre Übersetzung nach Anthropic Messages, sie zeigt also, was ein Body von mehreren Megabyte kostet. Direkt nacheinander liegt alles, was eine Anfrage braucht, im Speicher, sodass die Zahl die Arbeit an der Anfrage selbst ist: 50 KB prüfen, dekodieren und übersetzen. Im Takt treffen manche Anfragen auf einen Eintrag, der gerade neu geladen wird. Nach einer Pause ist jeder Eintrag älter als 30 Sekunden, und Kaeso hat ihn im Hintergrund neu geladen, weil die Sitzung ihn in der letzten Stunde genutzt hat; diese Zeile zeigt, was die erste Anfrage nach der Pause eines Agenten kostet. Nach einer Pause von einem Tag oder, auf einer Installation mit vielen genutzten Projekten, von mehr als einer Stunde, auf die das Szenario nicht wartet, sind die Einträge abgelaufen, und die erste Anfrage wartet auf PostgreSQL und Valkey. Der Schlüssel des Mock-Anbieters ist ein API-Schlüssel: Das Szenario deckt kein Anbieterkonto ab, das sich anmeldet und sein Token erneuert.

Ein Gateway, das alles behält, was eine hängende App nicht liest, wächst bis zum Leerlauf-Zeitlimit um die Chunks des Mocks. Das zeigt sich als Wachstum pro Stream weit über dem Wert pro offenem Stream eines Laufs ohne langsame Clients.

Der Bericht nennt auch die Version von Kaeso, den Commit und den Build, CPU, Kerne und Speicher des Rechners sowie jeden Parameter. Vergleichen Sie Läufe vom selben Rechner mit Release-Builds: Die Clients und der Mock-Anbieter nehmen dem Gateway auf demselben Rechner CPU weg.

## Prüfungen

Ein Lauf schlägt fehl, und der Befehl endet mit einem Fehler, wenn eine Prüfung fehlschlägt. Die Prüfungen gelten der Korrektheit, nie der Zeit:

- Jede Anfrage und jeder Stream wurde abgeschlossen, auch die einzelnen neuen Streams, außer denen, die die Verbindung trennten oder nicht mehr lasen.
- Jeder Abbruch erreichte den Mock-Anbieter als geschlossener Stream.
- Jeder hängende Stream endete, und Kaeso protokollierte jeden als `client_stalled`.
- Der Speicher des Gateways wuchs um weniger als 1 MiB pro Stream, während einige Clients nicht mehr lasen.
- Nach keinem Szenario blieb beim Mock-Anbieter ein Stream offen.
- Jeder Tool-Aufruf über das MCP-Portal erreichte den MCP-Server.
- Die eingebauten Regeln fanden jeden Wert, der in ihren Text gesetzt wurde.

`cargo coverage-gateway` führt den Benchmark mit `--smoke` aus (`crates/kaeso-bench/tests/smoke.rs`), sodass CI bei jeder Änderung am Gateway jedes Szenario in kleiner Größe ausführt.

## Zwei Builds vergleichen

`compare` misst zwei gebaute Gateways gegeneinander, etwa eines mit einer Änderung und eines ohne. Es startet beide Runde für Runde in gemischter Reihenfolge auf frischen Datenbanken: ohne Anfrageprotokolle, mit ihnen und mit TLS zum Anbieter:

```bash
cargo run --release -p kaeso-bench --no-default-features -- compare \
  --baseline ./before/kaeso-instance --candidate ./after/kaeso-instance \
  --rounds 10 --out target/compare
```

`compare.md` und `compare.json` im Ausgabeordner enthalten für jede dieser Einstellungen die Anfragen pro Sekunde und die CPU-Zeit pro Anfrage bei 64 Clients, was Kaeso bei 16 Clients im Median und im 99. Perzentil hinzufügt, die CPU-Zeit jeder Art von Anfrage und den höchsten Speicherbedarf. Jeder Unterschied ist das Mittel über die Runden mit seinem 99-%-Intervall; schließt das Intervall die Null ein, ist es kein Unterschied. `--gateway-cpus 0,1` hält das Gateway auf eigenen CPUs, und `--expect-faster` schlägt fehl, wenn der Kandidat bei 64 Clients nicht in jeder Einstellung weniger CPU-Zeit pro Anfrage braucht oder eine Art von Anfrage in allen dreien mehr. Der nächtliche Workflow **Gateway trial** vergleicht so das Gateway, das mit einem [aufgezeichneten Profil](releasing.md#das-profil-des-gateways) gebaut ist.

## Release-Benchmark

Ein stabiles Release kann gegen das stabile Release davor gemessen werden, auf einem DigitalOcean-Droplet, das für den Lauf angelegt und danach gelöscht wird. Welche Releases gemessen werden, entscheidet der Maintainer. Die Ergebnisse stehen im Repository [kaeso-benchmarks](https://github.com/logicplanes/kaeso-benchmarks): `X.Y.Z/benchmark.json` und `X.Y.Z/benchmark.md` für jede gemessene Version und eine Tabelle dieser Versionen in seinem README.

```mermaid
sequenceDiagram
  accTitle: Der Release-Benchmark
  accDescr: Der Maintainer legt über die DigitalOcean-API ein Droplet an und führt den Benchmark darauf über SSH aus, holt die Ergebnisse, löscht das Droplet und committet die Ergebnisse ins Repository kaeso-benchmarks.
  participant maintainer as Maintainer
  participant api as DigitalOcean-API
  participant droplet as Droplet
  participant results as kaeso-benchmarks
  maintainer->>api: Droplet mit den öffentlichen Schlüsseln des Laufs anlegen
  maintainer->>droplet: SSH: Tag des Releases klonen, scripts/benchmark/run.sh ausführen
  droplet-->>maintainer: benchmark.json und benchmark.md
  maintainer->>api: Droplet löschen und prüfen, dass es weg ist
  maintainer->>results: Ergebnisse und Übersicht committen
```

### Was wo läuft

- **Der Lauf wird** von einem Server des Maintainers gesteuert, nicht aus GitHub Actions, sodass der Release-Lauf nie auf ihn wartet und kein Workflow ein DigitalOcean-Token erreicht. Jeder Lauf bekommt ein eigenes SSH-Schlüsselpaar und einen eigenen Host-Schlüssel; der Host-Schlüssel ist gepinnt, und per SSH kommt nur die Adresse dieses Servers an das Droplet.
- **Das Droplet** ist ein `c-4` mit 4 dedizierten CPUs und 8 GB unter Ubuntu 24.04 (`ubuntu-24-04-x64`), für jedes Release dasselbe; `benchmark.json` hält die Region fest, in der es lief. Es hält kein Secret. Es klont den Tag des neuen Releases und führt `scripts/benchmark/run.sh` aus, das beide Releases abwechselnd misst, je dreimal: A B B A A B, damit nicht immer dasselbe Release zuerst läuft. Jeder Lauf bekommt frische Datenbanken auf dem Entwicklungs-Stack.
- **Gemessen wird** das Gateway, das Menschen installieren: das veröffentlichte Image `kaeso-gateway` jedes Releases für die Architektur der Maschine, mit dem Digest, den seine `release.json` nennt. Das Programm wird aus dem Image geholt und läuft in einem Container neben den Clients und dem Mock-Anbieter.
- **Ein einziges `kaeso-bench` treibt beide an**, gebaut aus dem Tag des neuen Releases. Clients und Mock-Anbieter sind also für beide Releases dieselben.
- **Aufräumen**: Das Droplet wird gelöscht, wenn der Lauf endet, wie auch immer er endet, und es wird geprüft, dass es weg ist. Ein Droplet, das seinen Lauf überdauert, schaltet sich nach 12 Stunden selbst aus.

### Selbst ausführen

`scripts/benchmark/run.sh` führt denselben Benchmark auf jeder Maschine mit Ubuntu 24.04 aus und braucht kein GitHub-Token. Als root auf einer frischen Maschine installiert es zuerst, was es braucht:

```bash
sudo scripts/benchmark/run.sh --version 1.4.0 --baseline 1.3.2 --out /var/tmp/bench-out
```

Es schreibt `benchmark.json`, `benchmark.md`, den Plan, die Maschine und den Bericht jedes Laufs ins Ausgabeverzeichnis. Vor der ersten Runde probiert es jedes Release in kleiner Größe aus und bricht mit dem Ende seiner Logs ab, wenn sich eines nicht messen lässt oder eine Prüfung nicht besteht. Das geht mit Releases ab 0.7.0; älteren fehlen die eingebauten Regeln, die der Benchmark einrichtet. Es endet mit einem Fehler, wenn eines der beiden Releases keinen Lauf hat, der zählt. Lassen Sie `--baseline` weg, um mit dem Release davor zu vergleichen. `--smoke` prüft das Werkzeug in Minuten, mit den Größen, die CI nutzt; `--rounds` legt die Läufe pro Release fest, standardmäßig 3.

### Den Bericht lesen

Die Tabelle des Berichts zeigt für jedes Szenario den Median der drei Läufe jedes Releases, in Klammern den niedrigsten und den höchsten, und die Änderung. Eine Änderung ist eine Regression, wenn alle drei Bedingungen zutreffen:

- Sie ist mehr als 10 % schlechter.
- Jeder Lauf des neuen Releases ist schlechter als jeder Lauf des Releases davor.
- Die Mediane liegen weiter auseinander als die Läufe jedes der beiden Releases untereinander.

Der Bericht nennt jede Regression.

**Auf einer vollen Maschine wird das erste Byte nicht beurteilt.** War die Maschine mit beiden Releases zu mindestens 95 % beschäftigt, während alle Streams offen waren, zeigt Added time to first byte, wie lange Arbeit auf einen Prozessor wartet, und unterscheidet sich zwischen Läufen desselben Releases bis zum Dreifachen. In der Zeile steht dann **machine full, not judged** anstelle eines Urteils. Beide Werte und die Änderung bleiben stehen, und **Machine busy, all open** zeigt die Last. Ein Release, das die Maschine allein füllt, wird weiterhin beurteilt, und eines, das mehr CPU-Zeit braucht, zeigt das in **Gateway CPU per stream**; dieser Wert bleibt auch auf einer vollen Maschine gleichmäßig.

Absolute Zahlen hängen vom Host ab, auf dem ein Droplet landet. Vergleichen Sie die beiden Releases innerhalb eines Berichts: Sie liefen auf derselben Maschine, in derselben Stunde, abwechselnd. Der Bericht nennt das CPU-Modell, den Kernel, die Docker-Version, Größe, Region und Image des Droplets und beide Commits.

**Berichte ab 0.10.7 messen die veröffentlichten Images.** Frühere Berichte maßen ein Gateway, das aus jedem Tag in `kaeso-bench` eingebaut war, mit anderen Compiler-Einstellungen als das Image, und durchsuchten den Text der eingebauten Regeln ohne das Gateway. Vergleichen Sie die beiden Releases innerhalb eines Berichts, und lesen Sie den Schritt von einem früheren zu einem späteren Bericht nicht als Änderung an Kaeso. Der Bericht nennt beide Images und den Commit von `kaeso-bench`.

**Berichte nach 0.11.8 messen neue Streams, während alle offen sind.** Bis 0.11.8 war **Added time to first byte** die Zeit der Streams, während sie sich alle auf einmal öffneten. Sie schwankte von Lauf zu Lauf desselben Releases um etwa ein Viertel, und eine Regression musste nicht größer sein als eine solche Schwankung. Vergleichen Sie die alte Zahl nicht mit **Added time to first byte p50, all open**.

**Berichte nach 0.12.0 beurteilen das erste Byte nur auf einer Maschine mit Reserven.** Der Bericht zu 0.12.0 nannte das erste Byte bei 5.000 Streams eine Regression, und 22 weitere Runden auf einer Maschine, die mit beiden Releases voll war, bestätigten sie nicht. Seitdem laufen die Streams auch mit 2.500, wo die Maschine Reserven hat, und der Bericht zeigt, wie beschäftigt sie war und wie viel CPU-Zeit jeder Stream brauchte. Füllen beide Releases die Maschine, steht das erste Byte im Bericht, wird aber nicht beurteilt. Frühere Berichte bleiben, wie sie sind.

Ein Lauf, dessen Gateway eine andere Version nennt als sein Release, zählt nicht. Ein Lauf, der eine Prüfung nicht besteht, behält seine Zahlen, und der Bericht nennt die Prüfung unter **Runs with problems**.

## Nächste Schritte

- [Tests](testing.md): Führen Sie jede Prüfung aus, die eine Änderung bestehen muss.
- [Leistung](../self-hosting/performance.md): Vergleichen Sie Kaeso mit LiteLLM, Bifrost und Portkey in BerriAIs Benchmark.
- [Zustand und Metriken](../self-hosting/monitoring.md): Beobachten Sie den Overhead von Kaeso in einer laufenden Installation.
- [Ablauf einer Anfrage](../concepts/request-flow.md#fehlgeschlagene-streams): Sehen Sie, wie Kaeso Streams beendet, die scheitern oder hängen.
