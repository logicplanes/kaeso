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
- **Der Anfrageweg** ist der, den die meisten Apps nehmen: Die Clients rufen `POST /v1/chat/completions` im Format OpenAI Chat Completions für `gpt-4o` auf. Kaeso übersetzt jede Anfrage für den Mock in das Format OpenAI Responses und jede Antwort zurück.
- **Der Mock-Anbieter** schreibt den ersten Chunk einer Antwort sofort und die weiteren in einem festen Abstand, standardmäßig 100 ms. Bei vier Tokens pro Chunk sind das 40 Tokens pro Sekunde und Stream.
- **Die Clients** öffnen eine Verbindung pro Stream, höchstens 100 auf einmal. Sie schließen Verbindungen mit einem Reset, damit ein Lauf mit Tausenden Streams die lokalen Ports nicht aufbraucht.

## Ausführen

Diese Optionen wählen die Szenarien und ihre Größen; ohne sie gelten alle Szenarien und Standardwerte:

| Option | Standard | Legt fest |
| --- | --- | --- |
| `--scenarios` | Alle | Die Szenarien, durch Kommas getrennt: `baseline`, `streams`, `cancellation`, `slow-clients`, `mixed`, `portal`, `agent`, `masking` |
| `--baseline-requests`, `--baseline-concurrency` | 20.000, 64 | Nicht gestreamte Anfragen der Baseline und die Verbindungen, über die sie laufen |
| `--streams` | 100, 1.000, 5.000 | Anzahlen gleichzeitiger Streams, je ein Lauf |
| `--gap-ms`, `--chunks` | 100, 100 | Der Abstand des Mocks zwischen zwei Chunks und die Chunks eines Streams |
| `--cancel-streams`, `--cancel-share` | 1.000, 0,3 | Streams im Abbruch-Szenario und der Anteil, der die Verbindung trennt |
| `--slow-streams`, `--slow-share` | 1.000, 0,1 | Streams im Szenario mit langsamen Clients und der Anteil, der langsam liest |
| `--slow-read-every-ms` | Nie | Wie oft ein langsamer Client nach seinem ersten Chunk liest |
| `--idle-timeout-ms` | 5.000 | `KAESO_UPSTREAM_STREAM_IDLE_TIMEOUT` des Gateways |
| `--mixed-streams` | 1.000 | Streams im gemischten Szenario |
| `--opening` | 100 | Streams, die die Clients gleichzeitig öffnen |
| `--agent-requests`, `--agent-paced-requests`, `--agent-every-ms` | 300, 300, 250 | Streams direkt nacheinander und im Takt im Agenten-Szenario und die Millisekunden von einem getakteten Stream zum nächsten |
| `--agent-paused-requests`, `--agent-pause-ms` | 5, 31.000 | Streams, die das Agenten-Szenario jeweils nach einer Pause sendet, und diese Pause in Millisekunden |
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

## Szenarien

Jedes Szenario beginnt mit einem frischen Gateway:

- **Baseline.** Die Clients senden nicht gestreamte Anfragen, so schnell das Gateway sie beantwortet, danach dieselben Anfragen direkt an den Mock.
- **Gleichzeitige Streams.** Die Clients öffnen jede Anzahl Streams, lesen jeden Chunk und schließen. Dieselben Streams laufen auch gegen den Mock-Anbieter allein, ohne Kaeso.
- **Abbrüche.** Ein Anteil der Streams trennt die Verbindung an einer Stelle zwischen einem Fünftel und vier Fünfteln des Streams. Ihre Mock-Streams enden nie von selbst, sodass jeder Abbruch eine Anfrage beim Anbieter zu schließen hat. Die anderen lesen bis zum Ende.
- **Langsame Clients.** Ein Anteil der Clients liest den ersten Chunk und hört dann auf, mit einem kleinen Empfangspuffer, während der Mock ohne Ende jede Millisekunde ein Text-Delta von 4 KiB schreibt. Sie nutzen ein zweites Projekt, das keine Inhalte protokolliert, sodass der Speicher des Gateways zeigt, was es für sie puffert, und nicht die Antwort, die es für das Protokoll behält. Die anderen lesen normal.
- **Gemischt.** Streams, Abbrüche und langsame Clients zugleich, neben nicht gestreamten Anfragen, so schnell das Gateway sie beantwortet.
- **MCP-Portal.** Nach 50 Aufwärmaufrufen rufen die Clients 10 Sekunden lang über 8 Verbindungen (mit `--smoke` 1 Sekunde über 2) ein lesendes Tool des Mock-MCP-Servers über das [MCP-Portal](../concepts/mcp-portal.md) eines Projekts auf. Es meldet Aufrufe pro Sekunde, Kaesos Zeit, die des MCP-Servers und die CPU des Gateways pro Aufruf.
- **Agenten-Sitzung.** Ein Client sendet die Streams der Sitzung eines Coding-Agenten, einen nach dem anderen über eine Verbindung. Jede Anfrage hat etwa 50 KB im Format Anthropic Messages: einen System-Prompt, 24 Tool-Definitionen mit ihren Schemas und ein Gespräch aus Tool-Aufrufen und ihren Ergebnissen. Sie verlangt einen Alias, dessen Route einen Schritt hat, das OpenAI-Responses-Modell des Mocks, in einem Projekt, das Inhalte protokolliert. Die Streams laufen zuerst direkt nacheinander, dann einer alle 250 ms über mehr als die 30 Sekunden, nach denen Kaeso die Einstellungen eines Projekts neu lädt, dann jeder nach einer Pause, die länger ist. Zuletzt kommt eine späte Runde einer Codex-Sitzung, direkt nacheinander: etwa 3 MB im Format OpenAI Responses, mit Anweisungen, 24 Tools und 600 Runden aus Reasoning, einem Funktionsaufruf und seiner Ausgabe, für das Anthropic-Messages-Modell des Mocks.
- **Eingebaute Regeln.** Die [eingebauten Regeln der Guardrails](../console/guardrails.md#eingebaute-regeln), jeder Detektor auf Maskieren, durchsuchen etwa 16 MiB (mit `--smoke` 1 MiB) agentenartigen Text mit einer E-Mail-Adresse, einer Telefonnummer, einem Schlüssel und einer IP-Adresse in jeder Zeile. Das läuft im Prozess des Benchmarks, ohne das Gateway, und meldet, wie lange die Suche dauerte und wie viele MiB pro Sekunde das sind.

## Zahlen lesen

Jede Zeit erscheint als Perzentile über alle Anfragen oder Chunks eines Laufs:

| Zahl | Bedeutet |
| --- | --- |
| Requests/s | Nicht gestreamte Anfragen, die das Gateway pro Sekunde beantwortet hat, die Zeit des Mocks eingeschlossen |
| Overhead | Die eigene Zeit von Kaeso, bevor es den Anbieter aufrief, aus dem Eintrag `kaeso` des [Headers `server-timing`](../api/replies.md#antwort-header). Sie beginnt, wenn die Anfrage den Handler von Kaeso erreicht, und lässt die Zeit aus, die der Client zum Senden des Bodys brauchte |
| Added latency | Ein Perzentil der Zeit des Clients für eine nicht gestreamte Anfrage über Kaeso, minus dasselbe Perzentil für dieselben Anfragen über ebenso viele Verbindungen direkt an den Mock. Das fügt der Aufruf eines Anbieters über Kaeso hinzu, die zusätzliche Verbindung eingeschlossen |
| Latency | Die Zeit des Clients für eine ganze nicht gestreamte Anfrage |
| Gateway CPU per request | Die CPU-Zeit, User und System, die der Gateway-Prozess während der Baseline verbraucht hat, geteilt durch ihre Anfragen, seine Hintergrundarbeit eingeschlossen. Das kostet jede Anfrage den Rechner, auf dem Kaeso läuft, ohne die Clients und den Mock |
| Added time to first byte | Die Zeit des Clients bis zum ersten Chunk minus die Zeit des Anbieters bis zur Antwort, den Eintrag `upstream` von `server-timing`. Sie enthält den Overhead, die Arbeit von Kaeso am ersten Chunk und die zusätzliche Verbindung |
| Added chunk gap | Ein Perzentil der Abstände zwischen den Lesevorgängen des Clients über Kaeso, minus dasselbe Perzentil mit dem Mock allein. Werte um null bedeuten, dass Kaeso zwischen Chunks keine Verzögerung hinzufügt |
| Gateway memory | Der residente Speicher des Gateway-Prozesses, mit `ps` gelesen: nach dem Aufwärmen, am Höchststand und als die meisten Streams offen waren |
| Per open stream | Der Speicher mit den meisten offenen Streams, minus der Speicher nach dem Aufwärmen, geteilt durch die dann offenen Streams |
| Disconnect to upstream closed | Vom Reset eines Clients, bis der Mock-Anbieter seinen Stream geschlossen sieht |
| Ended after the last read | Vom letzten Lesen eines langsamen Clients, bis der Mock-Anbieter seinen Stream geschlossen sieht. Das ist das Leerlauf-Zeitlimit plus der Moment, den der Mock braucht, um die Sockets und die Warteschlange von Kaeso zu füllen |
| Logged as client_stalled | Hängende Streams, gezählt von `kaeso_stream_failures_total{kind="client_stalled"}` |
| Growth per stream | Der Speicher am Höchststand minus der Speicher nach dem Aufwärmen, geteilt durch die Streams des Szenarios |
| Left open | Streams, die der Mock-Anbieter nach dem Szenario noch offen hatte |

Die Agenten-Sitzung berichtet den Overhead ihrer drei Arten zu senden getrennt, und die späte Runde in einer eigenen Tabelle. Deren Overhead ist vor allem das Dekodieren der Responses-Anfrage und ihre Übersetzung nach Anthropic Messages, sie zeigt also, was ein Body von mehreren Megabyte kostet. Direkt nacheinander liegt alles, was eine Anfrage braucht, im Speicher, sodass die Zahl die Arbeit an der Anfrage selbst ist: 50 KB prüfen, dekodieren und übersetzen. Im Takt treffen manche Anfragen auf einen Eintrag, der gerade neu geladen wird. Nach einer Pause ist jeder Eintrag älter als 30 Sekunden, und Kaeso hat ihn im Hintergrund neu geladen, weil die Sitzung ihn in den letzten 15 Minuten genutzt hat; diese Zeile zeigt, was die erste Anfrage nach der Pause eines Agenten kostet. Nach einer Pause von mehr als 15 Minuten, auf die das Szenario nicht wartet, sind die Einträge abgelaufen, und die erste Anfrage wartet auf PostgreSQL und Valkey. Der Schlüssel des Mock-Anbieters ist ein API-Schlüssel: Das Szenario deckt kein Anbieterkonto ab, das sich anmeldet und sein Token erneuert.

Ein Gateway, das alles behält, was eine hängende App nicht liest, wächst bis zum Leerlauf-Zeitlimit um die Chunks des Mocks. Das zeigt sich als Wachstum pro Stream weit über dem Wert pro offenem Stream eines Laufs ohne langsame Clients.

Der Bericht nennt auch die Version von Kaeso, den Commit und den Build, CPU, Kerne und Speicher des Rechners sowie jeden Parameter. Vergleichen Sie Läufe vom selben Rechner mit Release-Builds: Die Clients und der Mock-Anbieter nehmen dem Gateway auf demselben Rechner CPU weg.

## Prüfungen

Ein Lauf schlägt fehl, und der Befehl endet mit einem Fehler, wenn eine Prüfung fehlschlägt. Die Prüfungen gelten der Korrektheit, nie der Zeit:

- Jede Anfrage und jeder Stream wurde abgeschlossen, außer denen, die die Verbindung trennten oder nicht mehr lasen.
- Jeder Abbruch erreichte den Mock-Anbieter als geschlossener Stream.
- Jeder hängende Stream endete, und Kaeso protokollierte jeden als `client_stalled`.
- Der Speicher des Gateways wuchs um weniger als 1 MiB pro Stream, während einige Clients nicht mehr lasen.
- Nach keinem Szenario blieb beim Mock-Anbieter ein Stream offen.
- Jeder Tool-Aufruf über das MCP-Portal erreichte den MCP-Server.
- Die eingebauten Regeln fanden jeden Wert, der in ihren Text gesetzt wurde.

`cargo coverage-gateway` führt den Benchmark mit `--smoke` aus (`crates/kaeso-bench/tests/smoke.rs`), sodass CI bei jeder Änderung am Gateway jedes Szenario in kleiner Größe ausführt.

## Release-Benchmark

Jedes Release führt den vollständigen Benchmark gegen das Release davor aus, auf einem DigitalOcean-Droplet, das für den Lauf entsteht und danach gelöscht wird. Der [Release-Workflow](releasing.md#release-erstellen) ruft den Workflow **Benchmark** (`.github/workflows/benchmark.yml`) auf, sobald das GitHub-Release veröffentlicht ist. Ein fehlgeschlagener Benchmark zeigt sich in diesem Lauf, lässt das Release aber nie scheitern. Der Release-Lauf bleibt offen, bis der Benchmark endet, etwa 2 bis 3 Stunden; um vorher ein weiteres Release zu starten, brechen Sie den früheren Lauf ab: Sein Release ist schon veröffentlicht, und sein Droplet wird beim Abbruch gelöscht.

```mermaid
sequenceDiagram
  accTitle: Der Release-Benchmark
  accDescr: Der Runner erzeugt Schlüssel für den Lauf und legt über die DigitalOcean-API ein Droplet an. Er steuert das Droplet über SSH, holt die Berichte, löscht das Droplet und speichert den Vergleich im Branch benchmarks.
  participant runner as Runner
  participant api as DigitalOcean-API
  participant droplet as Droplet
  participant branch as Branch benchmarks
  runner->>api: Droplet mit den öffentlichen Schlüsseln des Laufs anlegen
  runner->>droplet: SSH: beide Tags bauen, abwechselnd ausführen
  droplet-->>runner: report.json jedes Laufs
  runner->>api: Droplet löschen und prüfen, dass es weg ist
  runner->>branch: benchmark.json und benchmark.md
```

### Was wo läuft

- **Der Runner** prüft, dass der Tag jedes Releases der Commit ist, den seine `release.json` nennt, erzeugt ein SSH-Schlüsselpaar und einen Host-Schlüssel für das Droplet, legt das Droplet an, steuert es über SSH und vergleicht die Berichte. Er löscht das Droplet, wenn der Job endet, wie auch immer er endet.
- **Das Droplet** ist ein `c-4` mit 4 dedizierten CPUs und 8 GB in `lon1` unter Ubuntu 24.04 (`ubuntu-24-04-x64`), für jedes Release dasselbe. Es baut `kaeso-bench` aus beiden Tags mit dem Release-Profil und führt dann das neue Release und das davor abwechselnd aus, je dreimal: A B A B A B. Jeder Lauf bekommt frische Datenbanken auf dem Entwicklungs-Stack.
- **Die Ergebnisse** stehen in der Zusammenfassung des Jobs, 90 Tage lang im Artefakt `benchmark` des Laufs mit dem Bericht und den Logs jedes Laufs und im Branch `benchmarks` als `X.Y.Z/benchmark.json` und `X.Y.Z/benchmark.md`.

### Den Bericht lesen

Die Tabelle des Berichts zeigt für jedes Szenario den Median der drei Läufe jedes Releases und die Änderung. Eine Änderung ist eine Regression, wenn sie mehr als 10 % schlechter ist und jeder Lauf des neuen Releases schlechter ist als jeder Lauf des Releases davor. Die Zusammenfassung nennt jede Regression; keine davon lässt das Release scheitern.

Absolute Zahlen hängen vom Host ab, auf dem ein Droplet landet. Vergleichen Sie die beiden Releases innerhalb eines Berichts: Sie liefen auf derselben Maschine, in derselben Stunde, abwechselnd. Der Bericht nennt das CPU-Modell, den Kernel, die Docker-Version, Größe, Region und Image des Droplets und beide Commits.

Ein Lauf, dessen Bericht eine andere Version oder einen anderen Commit als sein Tag nennt, zählt nicht. Ein Lauf, der eine Prüfung nicht besteht, behält seine Zahlen, und der Bericht nennt die Prüfung unter **Runs with problems**.

### Erneut ausführen

Starten Sie **Benchmark** auf `prod`, um den Benchmark eines Releases zu wiederholen oder ein älteres zu messen. Nur ein Admin des Repositorys kann einen Lauf mit Droplet von Hand starten oder wiederholen, da er Geld kostet; der Lauf, den der Release-Workflow startet, braucht nicht mehr. Lassen Sie `baseline` leer, um mit dem Release davor zu vergleichen:

```bash
gh workflow run benchmark.yml --ref prod -f version=1.4.0 -f baseline=1.3.2
```

Ein Probelauf tut alles außer DigitalOcean aufzurufen, auf jedem Branch. Der Runner vertritt das Droplet über SSH, mit Debug-Builds und den Größen von `--smoke`, und nichts wird im Branch gespeichert:

```bash
gh workflow run benchmark.yml --ref prod -f version=1.4.0 -f dry_run=true
```

Ohne Token schreibt der Benchmark eines Releases „No DigitalOcean token is set up yet, so this release has no benchmark.“ in seine Zusammenfassung und endet.

### Token und Sicherheit

Das DigitalOcean-Token ist das Secret `DIGITALOCEAN_BENCH_TOKEN` der Umgebung `benchmark`, die nur von `prod` aus bereitstellt und keine Prüfer verlangt, da eine Prüfung den Release-Lauf aufhalten würde. Release reicht das Secret beim Namen weiter, wie GitHub es für einen aufgerufenen Workflow verlangt, und einen Wert hat es nur im Benchmark-Job, dem einzigen Job in dieser Umgebung. Kein Pull Request, kein Fork und kein anderer Branch kann es lesen. Geben Sie dem Token eigene Bereiche und nichts darüber hinaus:

| Bereich | Wofür |
| --- | --- |
| `droplet:create`, `tag:create` | Das Droplet mit seinen Tags anlegen |
| `droplet:read`, `tag:read`, `sizes:read` | Darauf warten, alte Droplets finden, prüfen, dass die Größe angeboten wird |
| `droplet:delete` | Es löschen |
| `regions:read`, `image:read`, `snapshot:read`, `vpc:read`, `actions:read` | Von DigitalOcean mit den Droplet-Bereichen verlangt |

- **Das Droplet hält kein Secret**: kein DigitalOcean-Token, kein GitHub-Token und keinen SSH-Schlüssel aus dem DigitalOcean-Konto. Seine User Data tragen den öffentlichen Schlüssel des Laufs, einen für den Lauf erzeugten Host-Schlüssel und eine Firewall, die nur SSH von der Adresse des Runners hereinlässt. SSH nimmt nur diesen Schlüssel an, für einen Benutzer, ohne Passwörter und ohne Weiterleitungen. DigitalOcean schickt für jedes Droplet ein einmaliges Root-Passwort per E-Mail, da es keinen Schlüssel aus dem Konto bekommt; über das Netz nimmt nichts ein Passwort an, und das Droplet sperrt es, sobald es eingerichtet ist.
- **Der Runner pinnt den Host-Schlüssel des Droplets** und spricht daher mit keiner anderen Maschine. Das Token erreicht `curl` nur über dessen Standardeingabe, nie auf einer Befehlszeile, in einem Log oder in einer Datei.
- **Der Job löscht sein Droplet** und prüft, dass es weg ist. Jedes Droplet trägt den Tag `kaeso-bench` und einen mit der ID des Laufs. Geht ein Runner verloren, bevor er es löscht, schaltet sich das Droplet nach 3 Stunden selbst ab, was seine Arbeit beendet, nicht aber die Abrechnung, und der nächste Lauf löscht jedes `kaeso-bench`-Droplet, das älter als 3 Stunden ist. Es läuft immer nur ein Benchmark, und ein neuerer Lauf ersetzt einen, der noch wartet.
- **Nichts, was das Droplet zurückgibt, läuft als Code.** Der Runner liest seine Berichte als JSON und behält von seinem Text nur einfache Zeichen, und seine Logzeilen können keine Workflow-Befehle auslösen. Der einzige Job, der schreiben darf, hält kein DigitalOcean-Token, erreicht das Droplet nie und schreibt nur `X.Y.Z/benchmark.json` und `X.Y.Z/benchmark.md` aus dem geprüften Bericht.
- **Der Workflow** vergibt standardmäßig keine Berechtigungen und jedem Job nur, was er braucht, pinnt jede Action auf ihren Commit und läuft auf nichts, was ein Pull Request starten kann. `actionlint` und `zizmor` prüfen ihn in CI.

## Nächste Schritte

- [Tests](testing.md): Führen Sie jede Prüfung aus, die eine Änderung bestehen muss.
- [Leistung](../self-hosting/performance.md): Vergleichen Sie Kaeso mit LiteLLM, Bifrost und Portkey in BerriAIs Benchmark.
- [Zustand und Metriken](../self-hosting/monitoring.md): Beobachten Sie den Overhead von Kaeso in einer laufenden Installation.
- [Ablauf einer Anfrage](../concepts/request-flow.md#fehlgeschlagene-streams): Sehen Sie, wie Kaeso Streams beendet, die scheitern oder hängen.
