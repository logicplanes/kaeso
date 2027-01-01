---
title: Tests
description: Jede Prüfung, die eine Änderung bestehen muss, was jede Test-Suite abdeckt und wie Sie sie ausführen.
order: 4
---

Jede Änderung bringt Tests mit, die prüfen, was eine Person oder eine App sieht. Befehle laufen im Wurzelverzeichnis des Repositorys. Suites, die Datenbanken brauchen, benötigen den [Entwicklungs-Stack](stack.md).

## Bevor eine Änderung fertig ist

Jede Änderung besteht diese Prüfungen:

```bash
pnpm lint
pnpm format:check
pnpm typecheck
pnpm test
pnpm i18n
pnpm knip
pnpm build
pnpm licenses:check
pnpm release:check
pnpm e2e
```

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo coverage-kpp
cargo coverage-gateway
cargo test -p xtask -p kpp-conformance
cargo deny check
cargo deny --manifest-path crates/kaeso-codecs/Cargo.toml check
cargo sqlx prepare --workspace --check
cargo run -q -p kaeso-instance -- openapi | diff - openapi.json
```

Führen Sie dann diese für die Teile aus, die Sie geändert haben:

| Geändert | Außerdem ausführen |
| --- | --- |
| KPP | Die [SDK-Konformität](#sdk-konformität), `cargo test --doc -p kaeso-kpp -p kaeso-codecs` und die [Prüfungen der Fuzz-Targets](#fuzzing) |
| Das Gateway | Die [SDK-Suite](#sdk-suite) |
| `deploy/`, ein Dockerfile, die Paketierung | Den [Installationstest](#installationstest) und `docker build -f deploy/console.Dockerfile .` |
| `.github/workflows` | `actionlint`, `zizmor .github/workflows` |
| `apps/desktop` | Die [Tests der App für den Mac](#die-app-für-den-mac) |
| `apps/desktop-windows-linux` | Die [Tests der App für Windows und Linux](#die-app-für-windows-und-linux) |
| Eine Oberfläche | [Bilder vorher und nachher](#bilder-vorher-und-nachher) |

Die [Continuous Integration](#continuous-integration) führt dieselben Prüfungen für jeden Pull Request aus.

### Bilder vorher und nachher

Ein Pull Request, der ändert, was Personen sehen, zeigt es in Bildern vorher und nachher. Sie zeigen Hell und Dunkel, Telefon- und Desktopbreite, Englisch, dazu Deutsch und Chinesisch, wo sich Wörter ändern, und WebKit. Für die Konsole macht `pnpm shots` sie in einem Durchgang aus dem [Stack mit Beispieldaten](stack.md). Es baut die Konsole zweimal: an der Stelle, an der Ihr Branch `origin/dev` verlässt, und aus Ihrem Checkout. Dann zeigt es beide mit denselben Daten und schreibt eine Tabelle der Bilder nach `apps/console/.shots/out/pictures.md`:

```bash
pnpm shots /orgs/{org}/projects/{project}/keys --languages en,de,zh-CN
```

`{org}` und `{project}` stehen für die Organisation und das Projekt der Beispieldaten. `--plan` nimmt ein Modul, das Seiten und einen Schritt für jede auflistet, etwa das Öffnen eines Dialogs; `pnpm shots --help` listet alle Optionen. Sehen Sie sich jedes Bild in voller Größe an und beheben Sie, was falsch aussieht, bevor Sie pushen.

## TypeScript

| Befehl | Prüft |
| --- | --- |
| `pnpm lint` | ESLint oder oxlint in jedem Paket, mit Kaesos eigenen Regeln: Klassennamen nur für Layout, keine Farben außerhalb der Tokens, kein direkt in die Konsole geschriebener Text. Für die Dokumentation jede Seite mit `check:content` |
| `pnpm format:check` | Prettier |
| `pnpm typecheck` | TypeScript, nachdem die Bibliotheken in `packages/` gebaut sind |
| `pnpm test` | Vitest mit Coverage-Schwellen in beiden Bibliotheken, der Konsole und der Dokumentation. Danach die Tests von `scripts/`, darunter die [Versionsprüfung](releasing.md#die-version-im-repository) |
| `pnpm i18n` | Jeder Text der Konsole hat Deutsch und Chinesisch mit denselben Platzhaltern, und nichts ist übrig ([Übersetzungen](translations.md#prüfen)) |
| `pnpm knip` | Ungenutzte Dateien, Exporte und Abhängigkeiten |
| `pnpm build` | Jeden Produktions-Build und seine Bundle-Budgets. Der Build der Dokumentation führt danach `scripts/check-site.mjs` aus, das die Sitemap und den `<head>` jeder Seite prüft |
| `pnpm licenses:check` | Nach einem Build: die Lizenz jedes Pakets, dessen Code ausgeliefert wird ([Lizenzrichtlinie](contributing.md#abhängigkeit-hinzufügen)) |
| `pnpm release:check` | Nach einem Build: beide Bibliotheken so gepackt, wie npm es tut, mit jeder Datei, die sie ausliefern müssen, in einer Version |
| `pnpm e2e` | Playwright in Konsole, Dokumentation und Werkbank, nacheinander. Die Suite der Werkbank testet deren Build, führen Sie also zuerst `pnpm build` aus |

`pnpm --filter <package> <script>` führt das Skript eines Pakets aus. Die Pakete heißen `kaeso-console`, `kaeso-docs`, `kaeso-workbench`, `@logicplanes/kaeso-ui` und `@logicplanes/kaeso-tokens`. Nachdem Sie eine Bibliothek geändert haben, führen Sie vor einem gefilterten Lauf `pnpm build:packages` aus. Die Coverage-Schwellen jedes Pakets stehen in seiner `vitest.config.ts` und steigen nur.

Playwright braucht Chromium und für die Suite der Werkbank und die Navigations-Spec der Konsole zusätzlich WebKit, die Sie einmalig installieren:

```bash
pnpm --filter kaeso-console exec playwright install chromium webkit
pnpm --filter kaeso-workbench exec playwright install webkit
```

### Die Konsole

Unit-Tests laufen in happy-dom gegen die Platform API, die pro Test gestubbt wird (`apps/console/src/test/network.ts`, mit Fixtures in `src/test/fixtures/`). `renderApp(path)` bindet die ganze Konsole unter einer Adresse ein, `renderUi` eine einzelne Komponente.

Tests prüfen, was eine Person sieht und welche Anfragen gesendet werden, und bestehen in jeder Reihenfolge. Um die Reihenfolge zu prüfen, führen Sie `pnpm --filter kaeso-console exec vitest run --sequence.shuffle` aus. Testdateien unter `src/routes` beginnen mit `-`, damit der Routengenerator sie überspringt.

Die End-to-End-Suite berührt den Entwicklungs-Stack nie. Sie startet einen eigenen, das Compose-Projekt `kaeso-console-e2e`, mit dem Gateway auf `127.0.0.1:28080` und der Konsole unter http://localhost:3100. Stack und Daten werden am Ende des Laufs entfernt. Um den Stack zwischen Läufen weiterlaufen zu lassen, starten Sie ihn selbst und teilen es der Suite mit:

```bash
node apps/console/scripts/stack.mjs up --e2e
KAESO_E2E_STACK=running pnpm --filter kaeso-console e2e
```

Die Specs bauen aufeinander auf, beginnend mit `01-public`, das die Installation einrichtet. CI führt sie in fünf Teilen aus, und eine neue Spec läuft in Teil 5, sofern `PART_1`, `PART_2`, `PART_3` oder `PART_4` in `.github/workflows/ci.yml` sie nicht nennt. Die Teile sollten etwa gleich lange dauern. Eine Spec, die ihre eigenen Daten mitbringt, kann in jedem Teil laufen. Eine lange wird deshalb in Dateien aufgeteilt und in kürzeren Teilen genannt, wie die Prüfungen auf Telefonbreite und Layoutverschiebungen nach Bereich und Breite. Ein Test schlägt bei jedem Fehler fehl, den der Browser meldet, auch bei einem `console.error`. Specs importieren deshalb `test` und `expect` aus `apps/console/e2e/support.ts`. Jede Spec läuft in Chromium, die Navigations-Spec zusätzlich in WebKit, der Engine der App für Mac.

Die End-to-End-Suite nutzt den Entwicklungsserver, und der kennt die Dateien nicht, in die der Build die Konsole aufteilt. Die Suite für das erste Laden öffnet im Build von jeder Art Seite eine, in Chromium und WebKit, mit den Daten der Unit-Tests und ohne Gateway, und lässt die Dateien in jeder Reihenfolge ankommen, auf die es ankommt: die eines Laderahmens bei jedem Schritt, den React macht, während die Seite wartet, und jede andere Datei zuletzt. Jedes Laden muss mit dem Inhalt der Seite enden, ohne dass etwas einen Fehler wirft:

```bash
pnpm --filter kaeso-console build
pnpm --filter kaeso-console first-load
```

Eine neue Art Seite kommt in `apps/console/first-load/pages.ts`, und was sie vom Gateway abfragt in `apps/console/src/test/first-load.ts`.

### Die Dokumentations-Website

Unit-Tests und End-to-End-Suite nutzen die Fixture-Seiten in `apps/docs/e2e/fixtures/content`, nie die echten Seiten, sodass eine Änderung an der Dokumentation nie einen Test bricht. `pnpm --filter kaeso-docs e2e` führt Playwright samt axe gegen einen Produktions-Build der Fixtures aus, in jeder Sprache und in Telefonbreite. `pnpm --filter kaeso-docs check:content` und der Build prüfen die echten Seiten. Die Tests des Diagramm-Renderers zeichnen in Chromium, daher braucht `pnpm test` das Chromium, das Playwright installiert.

### Die UI-Bibliothek und die Werkbank

Komponententests laufen in happy-dom mit Testing Library. Die allgemeinen Komponenten werden in [logicplanes/taso](https://github.com/logicplanes/taso) getestet, die eigenen von Kaeso hier.

Die Werkbank zeigt jeden Zustand der eigenen Komponenten von Kaeso. Ihre End-to-End-Suite führt Playwright gegen ihren Produktions-Build aus, führen Sie also zuerst `pnpm build` aus. Sie prüft die Barrierefreiheit mit axe in beiden Themes sowie Tastatur und Fokusringe. Außerdem prüft sie Schriftskala, Bewegung und Geometrie der Tokens sowie jede Komponentenseite in Telefonbreite. Ihre Tests der Navigation und des Medienspielers laufen zusätzlich in WebKit.

## Rust

Installieren Sie die Cargo-Werkzeuge einmalig:

```bash
cargo install cargo-deny cargo-llvm-cov cargo-nextest sqlx-cli --locked
```

| Befehl | Prüft |
| --- | --- |
| `cargo fmt --all --check` | Formatierung (`rustfmt.toml`) |
| `cargo clippy --workspace --all-targets --all-features -- -D warnings` | Lints, darunter kein `unwrap`, `expect`, `panic!` oder panikauslösendes Indexieren außerhalb von Tests (`Cargo.toml`, `clippy.toml`) |
| `cargo test --workspace --all-features` | Jeden Test |
| `cargo coverage-kpp` | Die Tests von `kaeso-kpp` und `kaeso-codecs` unter `cargo llvm-cov`, mit ihrer Coverage-Schwelle |
| `cargo test --doc -p kaeso-kpp -p kaeso-codecs` | Die Beispiele in den READMEs beider Crates, ihrer Dokumentation auf docs.rs, die `cargo llvm-cov` nicht ausführt |
| `cargo coverage-gateway` | Die Tests aller anderen Crates außer `kpp-conformance` und `xtask` unter `cargo llvm-cov nextest`, jeder Test in einem eigenen Prozess und alle gleichzeitig, mit ihrer Coverage-Schwelle. Ein Test, der nach 5 Minuten noch läuft, wird beendet und schlägt fehl |
| `cargo test -p xtask -p kpp-conformance` | Die Aufgaben des Repositorys und den Konformitätsserver, die die Coverage-Befehle auslassen |
| `cargo deny check` | Lizenzen, Sicherheitshinweise, Verbote und Quellen jeder Abhängigkeit (`deny.toml`) |
| `cargo deny --manifest-path crates/kaeso-codecs/Cargo.toml check` | Die strengere Richtlinie von KPP: keine Runtime- oder HTTP-Crates in der Bibliothek |
| `cargo sqlx prepare --workspace --check` | Die Offline-Abfragedaten in `.sqlx/` passen zu den Abfragen |
| `cargo run -q -p kaeso-instance -- openapi \| diff - openapi.json` | `openapi.json` ist aktuell |

Die Coverage-Befehle sind Aliasse in `.cargo/config.toml`, wo auch ihre Schwellen und die ausgelassenen Dateien stehen. Tests, die die Datenbanken brauchen, schlagen fehl, statt übersprungen zu werden, wenn die Datenbanken fehlen.

`cargo coverage-gateway` führt außerdem jedes Szenario des [Gateway-Benchmarks](benchmark.md) in kleiner Größe aus. Es schlägt bei einem offen gebliebenen Stream fehl, bei einem Abbruch, der den Anbieter nie erreicht, oder bei Speicher, der ohne Grenze wächst, nie bei einer Zeit.

Die Integrationstests des Gateways in `crates/kaeso-server/tests/server` sind ein einziges Test-Binary mit einem Modul pro Datei, sodass das Gateway nur einmal hineingelinkt wird. `cargo test -p kaeso-server --test server limits::` führt die Tests aus `limits.rs` aus. Eine neue Datei braucht eine `mod`-Zeile in `main.rs`; ein Test im Binary schlägt fehl, wenn die Zeile fehlt. Ein Test, der einen Prozess für sich allein braucht, etwa `crates/kaeso-server/tests/inline_media_memory.rs`, der jede Allokation seines Prozesses zählt, bleibt eine Datei in `crates/kaeso-server/tests` und damit ein eigenes Binary.

`cargo sqlx prepare --check` braucht `DATABASE_URL=postgres://kaeso:kaeso@127.0.0.1:55432/kaeso` mit angewandten Migrationen. Das Gateway des Stacks wendet sie beim Start an. Ohne den Stack führen Sie `cargo sqlx migrate run --source crates/kaeso-store/migrations/postgres` aus.

`kaeso-kpp` und `kaeso-codecs` nennen das älteste unterstützte Rust als `rust-version` in ihrer `Cargo.toml`, und CI testet jedes Crate damit. Um das selbst zu tun, installieren Sie diese Version mit `rustup toolchain install <version>` und führen `cargo +<version> test --locked -p <crate>` aus.

### Testdatenbanken

Jeder Test legt eigene Datenbanken auf den Entwicklungsinstanzen von PostgreSQL, ClickHouse und Valkey an, sodass Tests ohne gemeinsamen Zustand parallel laufen. `kaeso-testkit` benennt und entfernt sie:

| Name | Angelegt von | Gelöscht |
| --- | --- | --- |
| `t_<uuid>` | `TestServices::start` in einem Test oder `kaeso-testkit fresh-services --temporary` | Wenn der Test endet, auch bei einer Panic, oder beim Aufräumen |
| `dev_<uuid>` | `kaeso-testkit fresh-services`, für ein [aus dem Quellcode gestartetes Gateway](stack.md#gateway-aus-dem-quellcode-starten) | Nur durch `kaeso-testkit drop-services dev_<uuid>` |
| `tpl_<hash>` | Der erste Test nach einer Änderung der Migrationen: eine PostgreSQL-Datenbank mit allen Migrationen, aus der jede Testdatenbank kopiert wird | Nie; für jeden Stand der Migrationen bleibt eine |

Der erste Test eines Prozesses räumt `t_`-Datenbanken auf, die älter als sechs Stunden sind und nicht mehr genutzt werden. Um die Datenbanken eines fehlgeschlagenen Tests zu behalten, führen Sie ihn mit `KAESO_TEST_KEEP_DATABASES=1` aus. Er gibt dann ihre Namen aus.

### Snapshots und Referenzen

Manche Tests vergleichen mit geprüften `insta`-Snapshots. Ändert sich einer, prüfen Sie den Diff und aktualisieren, was davon abhängt:

| Snapshot | Enthält | Ebenfalls aktualisieren |
| --- | --- | --- |
| `crates/kaeso-core/src/rights/snapshots/` | Jedes Recht und jede eingebaute Rolle | [Rechte](../concepts/rights.md) |
| `crates/kaeso-server/tests/server/snapshots/` | Jede Einstellung mit Standardwert und Beschreibung | [Konfiguration](../self-hosting/configuration.md) und `deploy/kaeso.example.toml` |
| `crates/kaeso-codecs/tests/snapshots/` | Die Ergebnisse der dialektübergreifenden Matrix und der Entscheidungsmatrix | Die Mapping-Seite des Dialekts ([KPP-Interna](kpp/index.md#tests)) |
| `crates/kaeso-mail/src/snapshots/` | Text und HTML jeder E-Mail | |

Drei weitere Tests wachen über Texte. `crates/kaeso-server/tests/server/error_copy.rs` prüft jede Meldung, die die Platform API senden kann, gegen die [Regeln für Fehlermeldungen](architecture/gateway.md#fehlermeldungen). `crates/xtask/tests/docs_paths.rs` prüft, dass jeder Repository-Pfad und jeder relative Link in den Markdown-Dateien im Wurzelverzeichnis und in `crates/`, `deploy/`, `e2e/`, `fuzz/` und `.github/` auf etwas Vorhandenes zeigt. `crates/kaeso-core/tests/supported_providers.rs` prüft, dass [Unterstützte Anbieter](../concepts/supported-providers.md) in jeder Sprache jeden Anbieter aus `PROVIDERS` mit seinen Formaten und seinem Host listet; ein neuer Anbieter bekommt dort also eine Zeile.

### Stabilitätssuite

`crates/kaeso-server/tests/server/stability` setzt die Funktionen, die lange, im Hintergrund oder über mehrere Gateways laufen, den Fehlern einer Live-Installation aus:

- Anbieter, die hängen, tröpfeln, die Verbindung abbrechen oder in einem Sturm ablehnen;
- PostgreSQL, ClickHouse und Valkey, die nicht mehr antworten, ablehnen, umschalten oder eine Antwort verlieren;
- ein Gateway, das mitten in einer Operation abstürzt, und zwei Gateways, die um dieselbe Arbeit konkurrieren.

Jedes Szenario prüft dasselbe: Jeder Zustand endet innerhalb einer Schranke, nichts wird doppelt oder gar nicht abgerechnet, nach einem Abbruch wird nichts mehr gesendet, und die Platform API zeigt, was gespeichert ist. `cargo test -p kaeso-server --test server stability::` führt sie aus.

| Werkzeug | Macht |
| --- | --- |
| `kaeso_testkit::faults::FaultProxy` | Ein TCP-Proxy vor einem beliebigen Server. Er reicht Bytes durch, lehnt ab, hält an, verzögert oder tröpfelt sie, bricht die offenen Verbindungen ab, friert sie wie bei einem Failover ein, während neue durchgehen, nimmt nach einer Anfrage nichts mehr an, was eine Verbindung sendet, wie ein hängender Server, oder lässt eine Anfrage durch und verliert ihre Antwort |
| `Stores` und `env_through` | Ein Fehler-Proxy vor jedem Speicher und ein Gateway, das seine Speicher über sie erreicht, während der Test sie direkt liest |
| `Isolated` | Ein weiteres Gateway derselben Installation auf einer eigenen Runtime. `crash()` beendet es wie einen abgeschossenen Prozess, sodass ein Test prüft, was das andere Gateway übernimmt |
| Die Marker des Mock-Anbieters | Ein Anbieter, der vor der Antwort oder mitten im Stream hängt, tröpfelt, die Verbindung abbricht oder in einem Sturm scheitert ([SDK-Suite](#sdk-suite)) |

Ein Szenario, das Minuten dauert, etwa eine Evaluierung mit 10.000 Einträgen, ist mit `#[ignore = "stability: nightly"]` markiert. Jeder Pull Request führt die übrigen mit den Tests des Gateways aus. Der Workflow **Stability** führt sie jede Nacht und bei jedem Push auf `prod` alle aus, wie dieser Befehl:

```bash
cargo nextest run --profile stability -p kaeso-server --test server --run-ignored all -E 'test(/^stability::/)'
```

## End-to-End-Tests

Die Suites in `e2e/` führen die offiziellen Python-SDKs von OpenAI, Anthropic, Google Gen AI, ElevenLabs, TypeSafe und MCP, festgelegt in `e2e/requirements.txt`, gegen die Encoder von KPP, das Gateway, sein MCP-Portal, eine frische Installation und das Helm-Chart aus. Richten Sie ihre virtuelle Umgebung einmalig ein:

```bash
python3 -m venv e2e/.venv
e2e/.venv/bin/pip install -r e2e/requirements.txt
```

### SDK-Konformität

```bash
e2e/.venv/bin/pytest -q e2e/conformance
```

Diese Suite prüft, dass die SDKs alles annehmen, was die Encoder von KPP erzeugen. Sie baut und startet `kpp-conformance`, einen Server in `crates/kpp-conformance`, auf einem zufälligen Port. Um einen Server zu nutzen, den Sie mit `cargo run --release -p kpp-conformance` gestartet haben, setzen Sie `KPP_CONFORMANCE_URL=http://127.0.0.1:8787`.

```mermaid
sequenceDiagram
  accTitle: Eine Konformitätsanfrage
  accDescr: Das SDK sendet eine Anfrage, deren Modell einen Quelldialekt und eine Fixture nennt. Der Server dekodiert sie mit dem Codec des Endpunkts, dekodiert die Fixture mit dem Codec des Quelldialekts in KPP, kodiert das mit dem Codec des Endpunkts und gibt Antwort, Stream oder Fehler zurück, die das SDK parst.
  participant SDK
  participant Server as kpp-conformance
  SDK->>Server: Anfrage, Modell „dialect:fixture“
  Note over Server: Mit dem Codec des Endpunkts dekodieren
  Note over Server: Die Fixture mit dem Codec des<br>Quelldialekts in KPP dekodieren
  Note over Server: Mit dem Codec des Endpunkts kodieren
  Server-->>SDK: Antwort, SSE-Stream oder Fehler
  Note over SDK: Parst sie
```

| Endpunkt | Codec | SDK-Aufrufe |
| --- | --- | --- |
| `POST /v1/messages` | `anthropic_messages` | `messages.create`, `messages.stream` |
| `POST /v1/messages/count_tokens` | `anthropic_messages` | `messages.count_tokens` |
| `POST /v1/chat/completions` | `openai_chat` | `chat.completions.create`, `chat.completions.stream` |
| `POST /v1/responses` | `openai_responses` | `responses.create`, `responses.stream` |
| `POST /v1/responses/input_tokens` | `openai_responses` | `responses.input_tokens.count` |
| `POST /v1/embeddings` | `openai_embeddings` | `embeddings.create` |
| `GET /v1/models`, `GET /v1/models/{id}` | `anthropic_messages` mit einem Header `anthropic-version`, sonst `openai_chat` | `models.list`, `models.retrieve` |
| `POST /v1beta/models/{model}:{method}` | `gemini`, oder `gemini_embeddings` für `embedContent` und `batchEmbedContents` | `models.generate_content`, `models.generate_content_stream`, `models.count_tokens`, `models.embed_content` (`google-genai`) |
| `GET /v1beta/models`, `GET /v1beta/models/{id}` | `gemini` | `models.list`, `models.get` (`google-genai`) |
| `POST /v1/images/generations`, `/v1/images/edits`, `/v1/images/variations` | `openai_images` | `images.generate` (auch gestreamt), `images.edit` mit Uploads, `images.create_variation` |
| `POST /v1/audio/speech` | `openai_speech` | `audio.speech.create` (Audio und `stream_format="sse"`) |
| `POST /v1/audio/transcriptions`, `/v1/audio/translations` | `openai_transcriptions` | `audio.transcriptions.create` in jedem `response_format` und gestreamt, `audio.translations.create` |
| `POST /v1/systemone` | `system_one`, JSON und Uploads | `system_one` mit Fragen, Assets, zusätzlichen Headern und Body-Feldern (`typesafe-sdk`), und seine Fehler; eine Verweigerung von OpenAI, die dort ankommt |
| `POST /v1/decisions` | `openai_decisions` | `decisions.create` mit jedem Eingabeelement, jeder Frage und jedem Cache-Feld, seine Fehler, und Antworten von System One, die dorthin wechseln (`openai`) |
| `POST /v1beta/decisions` | `gemini_decisions` | `decisions.create` mit jedem Inhaltsblock und Fragetyp, seine Fehler und Sicherheitssperren, und Antworten und Verweigerungen der anderen Formate, die dorthin wechseln (`google-genai`) |
| `/v1/videos`, `/v1/videos/{id}`, `/v1/videos/{id}/remix`, `/v1/videos/{id}/content` | `openai_videos`, antwortet mit jeder Job-Fixture jedes Video-Dialekts | `videos.create` (JSON und mit Upload), `videos.retrieve`, `videos.remix`, `videos.list`, `videos.download_content`, `videos.delete`, `videos.poll` |

Jede Antwort- und Stream-[Fixture](kpp/fixtures.md) jedes Generierungsdialekts läuft durch jeden Generierungsendpunkt, gestreamt und nicht gestreamt. Die Tests vergleichen, was das SDK geparst hat, mit dem, was KPP dekodiert hat (`GET /_expected`), sodass eine Übersetzung fehlschlägt, die Text, Tool-Argumente oder lesbares Reasoning verliert. Die Tests prüfen außerdem, dass strukturierte Ausgabe gültiges JSON bleibt und dass jede Fehler-Fixture den Fehler des SDKs mit dem richtigen Status auslöst (`e2e/conformance/test_errors.py`): `APIStatusError` in den SDKs von OpenAI und Anthropic, `APIError` in `google-genai`.

Modelllisten müssen so blättern und filtern, wie die SDKs es erwarten (`e2e/conformance/test_models.py`). `GET /_scenarios` listet jedes Szenario auf, das der Server anbietet.

### SDK-Suite

```bash
e2e/.venv/bin/pytest -q e2e/sdk
```

Diese Suite führt die SDKs gegen das Gateway aus, auf den Datenbanken der Entwicklung. Sie baut das Gateway und `kaeso-testkit`, startet den Mock-Anbieter und das Gateway und richtet Benutzer, Projekte, Anbieter-Schlüssel, Modelle und API-Schlüssel über die Platform API ein. Die Tests decken Streaming, Keepalives, Tools, Bilder, PDFs, Reasoning, beide Richtungen zwischen Anbietern, das Zählen von Token, Embeddings, Modelllisten, jede Fehlerklasse, Limits, Wiederholungen der SDKs und Verbindungsabbrüche ab. `e2e/sdk/test_google_genai_sdk.py` führt `google-genai` gegen `/v1`, seine Standardversion, und `/v1beta` aus: Generierung und Streams bei jedem Anbieter, Tool-Schleifen mit Geminis Thought Signatures und mit dem Denken von Claude, Token-Zählung, Embeddings, Modelllisten und Geminis Fehlerform. `e2e/sdk/test_audio.py` führt die Aufrufe des OpenAI-SDKs für Sprache, Transkription und Übersetzung aus, auf Modellen von OpenAI und ElevenLabs; `e2e/sdk/test_elevenlabs.py` führt das offizielle SDK `elevenlabs` gegen Kaeso aus: Text to Speech einfach, gestreamt und mit Zeitmarken, Speech to Text, Soundeffekte, Dialoge, die Modell- und Stimmenlisten und einen abgelehnten Verwaltungsaufruf. `e2e/sdk/test_videos.py` führt die Videoaufrufe des OpenAI-SDK gegen Jobs von SpaceX und MiniMax beim Mock-Anbieter aus: `create_and_poll`, ein hochgeladenes erstes Bild, Downloads mit `Range`, eine Datei-ID von Hailuo, Remix, Liste, Löschen und die abgelehnten Aufrufe.

Der Mock-Anbieter (`crates/kaeso-testkit/src/mock_provider.rs`) wählt seine Antwort anhand von Markierungen in der Anfrage:

| Markierung | Wirkung |
| --- | --- |
| `[mock:fixture=NAME]` im Prompt | Antwortet mit dieser Fixture im Format des Anbieters; `providers/<id>/<name>` wählt die Aufzeichnung eines Anbieters |
| `[mock:gate=NAME]` im Prompt | Hält die Anfrage fest, bis der Test das Gate öffnet |
| `[mock:steps=NAME]` im Prompt | Sendet das erste Event eines Streams, dann ein weiteres bei jedem Schritt, den der Test das Gate weiterschaltet |
| `[mock:gen=N]` im Prompt | Erfindet eine Antwort aus N Tokens, gestreamt als ein Text-Delta pro 4 Tokens mit 80 Tokens pro Sekunde oder der Rate, die `[mock:tps=N]` festlegt |
| `[mock:endless]` mit `[mock:gen=N]` im Prompt | Wiederholt die Text-Deltas des erfundenen Streams ohne Ende und kodiert jedes erst, wenn es gesendet wird. Bei mehr als einem Delta pro Millisekunde gehen die Deltas jeder Millisekunde als ein Chunk hinaus |
| `[mock:delta=C]` mit `[mock:gen=N]` im Prompt | Macht jedes Text-Delta der erfundenen Antwort mindestens C Zeichen lang statt 16 |
| `[mock:events=N]` im Prompt | Sendet nur die ersten N Ereignisse einer Stream-Fixture und beendet den Stream dort; mit `[mock:cut]` bricht die Verbindung nach ihnen ab statt nach der Hälfte des Streams |
| `[mock:tag=NAME]` im Prompt | Benennt den Stream, sodass `MockProvider::closed_at(NAME)` angibt, wann er vor seinem Ende geschlossen wurde |
| `[mock:stall]` im Prompt | Beantwortet eine ganze Antwort nie; ein Stream hält nach seinem ersten Event an und endet nie |
| `[mock:slow=MS]` im Prompt | Wartet vor jedem Event eines Streams nach dem ersten MS Millisekunden |
| `[mock:silence=MS]` im Prompt | Wartet nach dem ersten Event eines Streams einmal MS Millisekunden |
| `[mock:fail=MODEL FIXTURE]` im Prompt | Beantwortet die Anfragen an dieses Modell mit diesem Fehler-Fixture; `stall` antwortet nie, und ein dritter Teil in Millisekunden antwortet so spät |
| `[mock:choose=N]` im Prompt | Beantwortet jede Auswahlfrage einer Entscheidungsanfrage mit ihrer Option N, ab 0 gezählt, mit der Wahrscheinlichkeit, die sonst die erste Option bekommt |
| `[mock:refuse]` im Prompt | Beantwortet jede Frage einer Entscheidungsanfrage mit einer Ablehnung |
| `[mock:flaky=NAME N FIXTURE]` im Prompt | Lässt die ersten N Anfragen, die es tragen, mit diesem Fehler-Fixture scheitern, oder mit `drop` an einer abgebrochenen Verbindung, und beantwortet die folgenden |
| `[mock:key-fail=PART FIXTURE]` im Prompt | Lässt die Anfragen scheitern, deren Anbieter-Schlüssel PART enthält, sodass ein Schlüssel eines Pools scheitert, während ein anderer antwortet |
| `[mock:batch-running]`, `[mock:batch-fail]` in der Datei eines Batches | Hält den Batch am Laufen oder beantwortet diese Zeile mit einem 400 |
| `[mock:job=running]`, `[mock:job=unanswered]` im Prompt eines xAI-Videos oder einer ElevenLabs-Bilderzeugung | Der Job antwortet bei jeder Frage als laufend, oder jede Frage nach ihm bekommt eine 503 |
| Eine Modell-ID, die mit `unserved-` beginnt | Den Fehler „Modell nicht gefunden“ im Format des Anbieters |
| `[mock:gate=NAME]` im Anbieter-Schlüssel | Hält `GET /v1/models` und `GET /v1/models/{id}` fest |
| `[mock:models=absent]` im Anbieter-Schlüssel | Beantwortet beide Modell-Endpunkte mit einem bloßen 404 |
| `[mock:models=list-only]` im Anbieter-Schlüssel | Beantwortet nur `GET /v1/models/{id}` mit einem bloßen 404 |
| `[mock:models=list-refuses-key]` im Anbieter-Schlüssel | Beantwortet `GET /v1/models/{id}` mit einem bloßen 404 und `GET /v1/models` mit dem Fehler des Formats für einen falschen Schlüssel |
| `[mock:models=typesafe]` im Anbieter-Schlüssel | Beantwortet `GET /v1/models` mit der eigenen Modellliste von TypeSafe und `GET /v1/models/{id}` mit einem bloßen 404, wie TypeSafe |
| `[mock:models=endless]` im Anbieter-Schlüssel | Hält die Anthropic-Liste auf ihrer ersten Seite |

Auf den Kontopfaden von Cloudflare beantwortet der Mock Clef unter `…/ai/run/@cf/cloudflare/{model}` in der Hülle von Cloudflare; `[mock:error=NAME]` wählt dort den Fehler `recorded-NAME` aus `system_one/providers/cloudflare-ai-gateway/errors/`.

`MockProvider::gate()` erzeugt ein Gate und gibt seine Markierung zurück. `wait_for(n)` kehrt zurück, sobald `n` Anfragen es erreicht haben, und `open()` lässt sie alle durch. So hält ein Test eine Anfrage ohne Sleep in der Schwebe.

### MCP-Portal-Suite

```bash
e2e/.venv/bin/pytest -q e2e/mcp
```

Diese Suite führt das offizielle MCP-SDK für Python gegen das [MCP-Portal](../concepts/mcp-portal.md) eines Projekts aus, auf den Datenbanken der Entwicklung. Sie startet den Mock-MCP-Server (`kaeso-testkit mock-mcp`), der einen geheimen Header verlangt, und das Gateway. Dann fügt sie den Server mit diesem Header über die Platform API hinzu. Die Tests listen und rufen Tools in der Protokollversion `2026-07-28` und über den `initialize`-Handshake von `2025-11-25` auf und finden jeden Aufruf in den Anfrageprotokollen. Sie prüfen außerdem, dass das Portal ein Tool ablehnt, das das Projekt ausgeschaltet hat, und einen Schlüssel ohne Tool-Zugriff.

### Installationstest

```bash
e2e/.venv/bin/pytest -q e2e/install
```

Diese Suite baut die Images des Gateways, des Mock-Anbieters, der Konsole und des Updaters und startet `deploy/compose.yaml` aus einem sauberen Zustand, mit den Overrides in `e2e/install`. Sie schließt die Einrichtung beim ersten Start ab und ruft die Installation mit beiden SDKs auf. Sie prüft außerdem, dass PostgreSQL und ClickHouse dem Gateway keine Rechte geben, die es nicht braucht, und dass Valkey Verbindungen ohne sein Passwort ablehnt.

Außerdem startet sie das letzte Release aus seiner veröffentlichten `compose.yaml` und ersetzt es durch diesen Build, einmal von Hand und einmal über den Runner des Updaters. Ein dritter Lauf stoppt das Release für den Wechsel und kehrt zu ihm zurück, wie der Updater es tut, wenn ein Wechsel scheitert. Kein Dienst darf dabei ungesund werden, und die Sitzung, der Schlüssel und das Anfrageprotokoll von vorher müssen weiter funktionieren.

Das Image der Konsole führt wie in einer echten Installation auch Caddy aus. `KAESO_TEST_GATEWAY_IMAGE`, `KAESO_TEST_MOCK_IMAGE`, `KAESO_TEST_CONSOLE_IMAGE` und `KAESO_TEST_UPDATER_IMAGE` nutzen bereits gebaute Images.

### Kubernetes-Test

```bash
e2e/.venv/bin/pytest -q e2e/kubernetes
```

Diese Suite prüft das Helm-Chart in `deploy/helm/kaeso`. `test_chart.py` rendert es mit `helm template`, vergleicht es mit der Compose-Installation, der es folgt, und prüft jedes Manifest mit `kubeconform`; es braucht `helm` und für diesen einen Test `kubeconform` und dessen Schemas, die `python e2e/kubernetes/schemas.py` einmal herunterlädt, jedes aus einem festen Commit. `test_kind.py` installiert das Chart mit seinen mitgelieferten Datenspeichern und deren NetworkPolicies im Cluster des aktuellen Kontexts von `kubectl`, etwa einem [kind](https://kind.sigs.k8s.io)-Cluster mit geladenen Images. Es holt den Einrichtungslink, sendet eine Anfrage an den Mock-Anbieter, die das Anfrageprotokoll festhält, prüft, welche Pods die Datenspeicher erreichen, aktualisiert die Installation, während sie weiter antwortet, stellt Valkey auf eines außerhalb des Release um und schaltet das mitgelieferte ClickHouse aus und wieder ein. Eine zweite Installation liefert nur Valkey mit, in einem Namespace, der den Pod Security Standard „restricted“ durchsetzt, mit PostgreSQL und ClickHouse außerhalb des Release und einem eigenen Service-Account für die Migration. Eine dritte startet die Migration vor den Datenspeichern, auf einem ClickHouse-Volume, dessen erster Start unterbrochen wurde. Es läuft nur mit `KAESO_TEST_KIND=1`.

## Fuzzing

`fuzz/` enthält ein [cargo-fuzz](https://rust-fuzz.github.io/book/cargo-fuzz.html)-Target pro KPP-Decoder, `decode_<dialect>`, eines für den SSE-Parser, `sse`, eines für MCP-Nachrichten, `mcp`, eines für die Audiolänge, `audio_length`, und eines für die Bildgröße, `image_size`. Die Decoder-Targets prüfen, dass jeder Decoder beliebige Bytes ohne Panic annimmt und dass auch das Kodieren des Ergebnisses in jeden Dialekt keine Panic auslöst. Das Target `sse` prüft, dass der Parser dieselben Einträge liefert, egal wie die Eingabe geteilt ist. Das Target `mcp` prüft, dass jede Nachricht, die Kaeso liest, vollständig zurückgeschrieben wird, auch nach dem Umbenennen ihres Tools, und dass Header-Werte zu dem dekodieren, was kodiert wurde; sein Start-Korpus ist `crates/kaeso-mcp/fixtures`. Das Target `audio_length` prüft, dass beliebige Bytes eine Länge von höchstens einem Tag oder keine ergeben, ohne über seine Grenzen hinaus zu lesen. Das Target `image_size` prüft, dass eine gelesene Größe nie null ist und beim erneuten Lesen gleich bleibt. Das Target `decode_openai_realtime` prüft, dass jeder Text als Echtzeit-Ereignis gelesen oder mit einem `error`-Ereignis abgelehnt wird und dass ein `session.update` so zurückgeschrieben wird, wie es gelesen wurde. `fuzz/` ist ein eigener Cargo-Workspace, sodass `libfuzzer-sys` nie die Bibliotheks-Crates erreicht.

Jede Änderung prüft, dass die Targets bauen und formatiert und gelintet sind:

```bash
cargo check --manifest-path fuzz/Cargo.toml --bins
cargo fmt --all --check --manifest-path fuzz/Cargo.toml
cargo clippy --manifest-path fuzz/Cargo.toml --all-targets -- -D warnings
```

Um die Targets auszuführen, brauchen Sie eine Nightly-Toolchain und cargo-fuzz:

```bash
rustup toolchain install nightly
cargo install cargo-fuzz
```

Führen Sie ein Target mit einem Korpus-Ordner und den Fixtures des Dialekts als Startkorpus aus. Das Target `sse` nimmt jede Fixture:

```bash
mkdir -p fuzz/corpus/decode_openai_chat
cargo +nightly fuzz run decode_openai_chat \
  fuzz/corpus/decode_openai_chat crates/kaeso-codecs/fixtures/openai_chat \
  -- -max_total_time=600 -rss_limit_mb=2048 -max_len=65536
```

Der Workflow **Fuzz** lässt jedes Target jede Nacht 10 Minuten laufen und 30 Sekunden bei jedem Pull Request, der KPP, `crates/kaeso-mcp` oder `fuzz/` ändert; dort teilen sich zwei Jobs die Targets. Er schlägt bei einem Absturz fehl und behält die Eingabe als Artefakt: nachts `fuzz-crash-<target>`, bei einem Pull Request `fuzz-crash-<shard>`. Ein Absturz landet in `fuzz/artifacts/<target>/`. Reproduzieren Sie ihn mit `cargo +nightly fuzz run <target> <file>`, machen Sie daraus einen Regressionstest im Codec und korrigieren Sie dann den Codec.

## Die App für den Mac

Die Unit-Tests der Kaeso-App für den Mac liegen in `apps/desktop/KaesoTests`. Sie brauchen Xcode 26 oder neuer und [XcodeGen](https://github.com/yonaskolb/XcodeGen), das das Xcode-Projekt aus `project.yml` schreibt. Erzeugen Sie das Projekt und führen Sie dann die Tests aus, ad hoc signiert:

```bash
cd apps/desktop
xcodegen generate
xcodebuild test -project Kaeso.xcodeproj -scheme Kaeso \
  -destination "platform=macOS" CODE_SIGN_IDENTITY=-
```

`apps/desktop/AGENTS.md` enthält die Regeln der App, darunter die Brücke zwischen App und Konsole. [Kaeso-App für den Mac](../console/desktop-app.md) beschreibt die App für die Menschen, die sie nutzen.

## Die App für Windows und Linux

Die Kaeso-App für Windows und Linux liegt in `apps/desktop-windows-linux`: ein Rust-Crate in `src-tauri`, außerhalb des Cargo-Workspace und mit eigener `Cargo.lock`, und die Seite der Instanzauswahl in `src`. Unter Linux braucht das Crate GTK und WebKitGTK ([App selbst bauen](../console/desktop-app-windows-linux.md#app-selbst-bauen)). Führen Sie die Prüfungen des Crates aus, dann die der Seite:

```bash
cargo fmt --check --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml
cargo clippy --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --all-targets --locked -- -D warnings
cargo test --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml --locked
cargo deny --manifest-path apps/desktop-windows-linux/src-tauri/Cargo.toml check
pnpm --filter kaeso-desktop test
```

Starten Sie die App mit `pnpm --filter kaeso-desktop app dev` gegen den Entwicklungsserver der Seite, und sehen Sie sich jedes geänderte Fenster in Hell und Dunkel an, auf Englisch, Deutsch und Chinesisch. Die App folgt der Sprache des Systems; starten Sie sie unter Linux daher mit `LANGUAGE=de` oder `LANGUAGE=zh_CN`.

`apps/desktop-windows-linux/AGENTS.md` enthält die Regeln der App. [Kaeso-App für Windows und Linux](../console/desktop-app-windows-linux.md) beschreibt die App für die Menschen, die sie nutzen.

## Continuous Integration

Der CI-Workflow, `.github/workflows/ci.yml`, läuft für jeden Pull Request, bei jedem Push auf `dev` und innerhalb des Release-Workflows, der vor dem Tag jeden Job ausführt. Bei einem Pull Request und in einer Merge-Gruppe entscheidet sein erster Job, welche Bereiche sich geändert haben, und die Jobs unveränderter Bereiche werden übersprungen. Die eigenen Suiten der Konsole, der Docs-Site und der Werkbank (ihre Unit- und End-to-End-Tests, für die Konsole auch ihr Image) laufen nur, wenn sich diese App, `packages/` oder das Node.js-Setup des Workspace geändert hat; eine Änderung an einer Docs-Seite startet also nicht die der Konsole. Die Tests des Gateways, die Images, der Installationstest und der Kubernetes-Test laufen, wenn sich ein Crate geändert hat, aus dem das Gateway gebaut wird, nicht bei einer Änderung an den Crates, aus denen nur der Befehl `kaeso` entsteht; die veröffentlichten Crates haben eigene Jobs. Eine Datei, die Tests eines anderen Teils lesen, etwa die Fehlertexte der Konsole, gehört auch zu dessen Bereich; `scripts/ci-jobs.test.mjs` führt sie auf. GitHub hat nur wenige Macs zu vergeben, daher laufen die Jobs, die einen brauchen, nur, wenn sich etwas geändert hat, das sie testen: die der App für den Mac, wenn sich `apps/desktop` geändert hat, und die des Befehls `kaeso`, wenn sich der Befehl, ein Crate, aus dem er gebaut wird, oder ein Skript, das ihn packt, geändert hat. Beide laufen auch, wenn sich der Workflow ändert, in dem sie stehen. Macs mit Apple-Prozessor sind am knappsten, und ein Job kann Stunden auf einen warten. In einem Pull Request braucht daher nur eine Änderung an der App für den Mac einen: Der Befehl wird auf einem Intel-Mac gebaut, installiert und aktualisiert, der ihn auch für Apple-Prozessoren kompiliert, wenn sich eine Abhängigkeit, der Build oder das Packen geändert hat. Auf `dev` übernimmt sie **Arm Macs**, daher wartet CI dort auf keinen. Jeder andere Job läuft auf `dev`, außer dem, der die Prüfsummen und Manifeste der Archive des Befehls schreibt und dafür alle braucht. In einem Release läuft jeder Job vor **Tag**. Ein Job mit mehreren Prüfungen führt jede davon aus, auch nachdem eine fehlgeschlagen ist; ein Lauf zeigt also alles, was nicht stimmt. Ein neuer Push auf einen Pull Request bricht den Lauf davor ab. Ein Lauf auf `dev` läuft bis zum Ende, und der neueste der Pushes, die inzwischen kommen, läuft als nächster; ein Commit von `dev` ist also immer vollständig getestet.

Die einzige erforderliche Prüfung ist **CI**. Sie besteht, wenn **Changes** und **Repository checks** bestanden haben und jeder andere Job bestanden hat oder übersprungen wurde. Ein Pull Request nach `dev` lässt sich erst mergen, wenn sie grün ist ([Pull Request mergen lassen](contributing.md#pull-request-mergen-lassen)).

| Job | Führt aus |
| --- | --- |
| Changes | Entscheidet, welche Bereiche ein Pull Request ändert |
| Repository checks | In einem Pull Request keine Änderung an einer Datei, die [nur ein Release schreibt](releasing.md#die-mcp-ansicht); keine `TODO`-, `FIXME`-, `XXX`- oder `HACK`-Notizen in Kommentaren und keine Kommentare in Codeblöcken in Markdown; `actionlint` und `zizmor`, wenn sich ein Workflow geändert hat; `docker compose config` für beide Compose-Dateien, wenn sich `deploy/` geändert hat |
| Rust checks | `cargo fmt` und `cargo clippy` für den Workspace und `fuzz/`, `cargo check` der Fuzz-Targets, dann die PostgreSQL-Migrationen und `cargo sqlx prepare --workspace --check` |
| Test KPP | `cargo coverage-kpp` und die Doc-Tests von `kaeso-kpp` und `kaeso-codecs`, wenn sich eines davon geändert hat |
| Test CLI | `cargo test -p kaeso-cli` unter macOS (auf einem Intel-Mac) und Windows; unter Linux läuft es mit den Tests des Gateways oder, wenn sich das Gateway nicht geändert hat, in **Repository tooling** |
| Minimum Rust version | `cargo check` und `cargo test` jedes KPP-Crates mit seiner `rust-version` |
| Test gateway | `cargo coverage-gateway`, mit dem Entwicklungs-Stack, in zwei Shards, deren Zeilenabdeckung ein weiterer Job zusammenführt und gegen den Schwellenwert des Alias prüft |
| Repository tooling | `node scripts/version.mjs check`, die Tests der Bereiche von CI und des Release-Workflows und `cargo test -p xtask -p kpp-conformance`; wenn **Test gateway** nicht läuft, auch die Tests des Befehls `kaeso`, der Seite der unterstützten Anbieter und der Namen von Rechten in E-Mails, die die Dokumentation und die Konsole lesen |
| Rust dependencies | `cargo deny check`, mit der Richtlinie des Workspaces und der von KPP, wenn sich eine `Cargo.toml`, `Cargo.lock` oder eine Richtlinie geändert hat |
| Advisories | `osv-scanner scan source --recursive .`: jede Lockfile (`Cargo.lock`, `fuzz/Cargo.lock`, die `Cargo.lock` der App für Windows und Linux, `pnpm-lock.yaml`, jede `requirements.txt` und die `go.mod`, aus der das Caddy der Images gebaut wird) gegen die Datenbank von [OSV](https://osv.dev), die die Sicherheitshinweise von GitHub, RustSec, PyPA und Go enthält, in jedem Schweregrad. In einem Pull Request läuft der Job, wenn sich eine Lockfile oder eine `osv-scanner.toml` geändert hat |
| Published crates | `cargo publish --dry-run` und `cargo doc` mit Warnungen als Fehler für `kaeso-kpp` und `kaeso-codecs`, und `cargo semver-checks`: gegen die zuletzt veröffentlichte Version für ein Minor-Release und bei einem Pull Request gegen seine Basis für ein Patch-Release, außer er trägt das Label `breaking` |
| Fuzz runs | Der Workflow **Fuzz** mit 30 Sekunden je Target in zwei Jobs, wenn sich KPP, `crates/kaeso-mcp` oder `fuzz/` geändert hat; nicht bei einem Push auf `dev`, den der nächtliche Lauf abdeckt |
| SDK conformance | `pytest -q e2e/conformance` |
| SDK end-to-end and OpenAPI document | Baut das Gateway einmal, prüft, dass `openapi.json` aktuell ist, und führt dann `pytest -q e2e/sdk` und `pytest -q e2e/mcp` aus |
| Images (gateway, mock provider, updater, console) | Bauen die vier Images; der Job der Konsole prüft außerdem, dass ihr Image die Konsole mit einer Content Security Policy ausliefert. Ein Pull Request oder eine Merge-Gruppe baut die drei Rust-Images mit dem Profil `pr` aus `Cargo.toml`, das wie `dev` kompiliert und einen Bruchteil der Zeit braucht; `dev` und Releases bauen sie mit `release`, und auf `dev` baut **Images (pull request cache)** sie ein weiteres Mal mit `pr`, für die Caches, die Pull Requests lesen. Ein Pull Request, der nichts ändert, woraus ein Image gebaut wird, nimmt das ganze Image von dort |
| Install test | `pytest -q e2e/install` mit diesen Images |
| Kubernetes test | `pytest -q e2e/kubernetes` mit den Images von Gateway, Mock-Anbieter und Konsole, auf einem kind-Cluster |
| TypeScript checks | `pnpm knip`, dann gleichzeitig `pnpm format:check`, `pnpm lint` und `pnpm i18n`, dann `pnpm typecheck` |
| TypeScript test | `pnpm test`: die UI-Bibliothek in einem Job, die Tokens, die Docs-Site, die Werkbank, die Skripte, die MCP-Ansichten und die Seite der App für Windows und Linux in einem weiteren und die Konsole in drei Shards, deren Coverage ein weiterer Job zusammenführt und prüft |
| TypeScript build | `pnpm build`, `pnpm licenses:check` und `pnpm release:check`; seine Zusammenfassung sagt, ob das Gateway die [MCP-Ansicht](releasing.md#die-mcp-ansicht) enthält, die diese Quellen ergeben. In einem Pull Request vergleicht `node scripts/public-api.mjs` die npm-Pakete mit dem neuesten Release: Eine Prop, ein Export, ein Token oder ein Importpfad, der fehlt, neu verlangt wird oder weniger annimmt, lässt den Job fehlschlagen, außer `scripts/public-api-accepted.json` sagt, warum das nächste Minor-Release ihn wegnehmen darf |
| End-to-end console, docs und workbench | Das `e2e` jedes Pakets; die Konsole in fünf Teilen, von denen einer sie auch baut und ihre ersten Ladevorgänge prüft, die Werkbank in Shards, ihre Barrierefreiheitsprüfungen und ihre WebKit-Tests in je einem eigenen Job |
| App for Mac | Auf dem neuesten macOS-Image, mit Xcode 27: prüft, dass das Xcode-Projekt nicht committet ist, erzeugt es mit XcodeGen und führt die [Tests der App](#die-app-für-den-mac) aus, ad hoc signiert |
| App for Linux, App for Windows | Die [Prüfungen der App](#die-app-für-windows-und-linux), dann die Pakete: deb, rpm und AppImage unter Linux, wo das installierte deb starten muss, und das Installationsprogramm unter Windows. Die Pakete sind die Artefakte `desktop-linux` und `desktop-windows` |

Jobs, die `packages/tokens` und `packages/ui` gebaut brauchen, holen den Build aus einem Cache, dessen Schlüssel der Inhalt jeder versionierten Datei ist, die der Build liest, und bauen sie, wenn dieser Inhalt neu ist.

Schlägt ein End-to-End-Shard fehl, führt der Job **End-to-end console report** oder **End-to-end workbench report** die Ergebnisse der Shards zu einem HTML-Bericht zusammen, dem Artefakt `playwright-console` oder `playwright-workbench`.

Acht Workflows laufen nach Zeitplan:

- **Fuzz** läuft jede Nacht, wie unter [Fuzzing](#fuzzing) beschrieben.
- **Arm Macs** läuft jede Nacht und bei einem Push auf `dev`, der die App für den Mac oder den Befehl `kaeso` ändert: die Tests der App sowie der Befehl, auf einem Mac mit Apple-Prozessor gebaut, installiert und aktualisiert.
- **Stability** läuft jede Nacht und bei jedem Push auf `prod`: die ganze [Stabilitätssuite](#stabilitätssuite), einschließlich der Szenarien, die Minuten dauern.
- **Gateway trial** läuft jede Nacht und bei Pull Requests, die die Aufzeichnung oder den Bau der Images ändern: Er baut das Gateway wie ein Release mit einem [aufgezeichneten Profil](releasing.md#das-profil-des-gateways), auf amd64 und arm64, und veröffentlicht nichts. Er schlägt fehl, wenn dieses Gateway für jede Anfrage mehr als 10 KiB auf einmal kopiert; das zählt `scripts/benchmark/count-copies.sh`. Die Futures einer Anfrage entstehen in ihren Boxen, und ob das gelingt, zeigt erst das fertige Programm.
- **Audits** läuft jede Stunde: `cargo deny check` für den Workspace und KPP und die OSV-Prüfung von **Advisories** für jede Lockfile. Ein neuer Sicherheitshinweis zu einer Abhängigkeit auf `dev` lässt einen Lauf innerhalb der Stunde fehlschlagen, in der er erscheint, etwa dann, wenn ihn auch GitHubs Dependabot-Warnungen zeigen, auch wenn sich nichts ändert.
- **Pinned tools** läuft jeden Montag, nie bei einem Pull Request. Der Lauf schlägt fehl, wenn es für ein Werkzeug, das Dependabot nicht lesen kann, eine neuere Version gibt, die mindestens sieben Tage alt ist, und nennt jede Stelle, die es festlegt: Downloads wie Helm, `cargo install --version`, `tool: name@version`, die Swift-Pakete der App für den Mac, Node.js und pnpm. `node scripts/pinned-tools.mjs` prüft dasselbe lokal, wenn `gh` angemeldet ist. Ein absichtlich zurückgehaltenes Werkzeug steht mit Grund und Datum in `HELD` im Skript. Kann das Skript eine festgelegte Version nicht lesen, schlagen auch seine Tests fehl.
- **Codex types** läuft jeden Morgen, nie bei einem Pull Request. Der Lauf liest aus dem Quellcode der neuesten Codex-Version, welche Eingabeelemente, Inhaltsteile, Tools, Anfragefelder, Aufwandsstufen und Stream-Ereignisse Codex kennt, welche Felder jedes Element, jeder Teil und jedes Tool hat und welche davon fehlen dürfen, und vergleicht sie mit `crates/kaeso-core/tests/coding_apps/types.json`. Ist etwas neu oder steht es nicht mehr dort, wo das Skript es liest, schlägt der Lauf fehl und öffnet ein Issue, das es nennt, eines je Version. Solange dieses Issue offen ist, sind spätere Läufe erfolgreich. `node scripts/codex-wire.mjs --renew` schreibt die neue Liste. Für alles, was Codex sendet, schlägt der Test `coding_apps` danach fehl, bis `cases.json` daneben eine Anfrage mit jedem neuen Typ und Feld enthält, und sein Snapshot zeigt, was jeder Anbieter davon bekommt. Stream-Ereignisse liest Codex nur, deshalb verlangt kein Test ein neues: Prüfen Sie, ob die Streams von Kaeso es brauchen.
- **Scorecard** läuft jeden Dienstag und nach jedem Push auf `dev`. Die [OpenSSF Scorecard](https://scorecard.dev) prüft die Sicherheitspraktiken des Repositorys, etwa angepinnte Actions, Token-Rechte und Branch-Schutz. Sie veröffentlicht die Bewertung und zeigt ihre Befunde unter **Security › Code scanning**.

**Unstarted jobs** läuft, wenn ein Lauf von CI, Arm Macs oder Release fehlgeschlagen ist. Einen Job, den nach etwa 15 Minuten keine Maschine übernommen hat, meist einen für einen arm64-Mac, beendet GitHub als abgebrochen, und der Lauf schlägt mit ihm fehl. Ist das der einzige Fehler eines Laufs und gibt es keinen neueren Lauf seines Branches, startet der Workflow diese Jobs erneut, bis zu sechsmal. Ein Lauf mit einem anderen Fehler oder einer, den jemand abgebrochen hat, bleibt, wie er ist. In einem Release warten die Jobs einer geschützten Umgebung erneut auf Ihre Freigabe, und der Workflow wartet insgesamt dreieinhalb Stunden.

**Claude Security** läuft bei jedem Pull Request aus einem Branch dieses Repositorys, der kein Entwurf ist, außer bei denen von Dependabot, solange die Repository-Variable `CLAUDE_SECURITY` auf `on` steht. Das [Claude-Security-Plugin](https://code.claude.com/docs/en/claude-security) durchsucht die Änderung nach Sicherheitslücken und veröffentlicht ein Review, mit Vorschlägen zur Behebung, wo es welche hat. Ein kritischer oder hoher Befund lässt den Job fehlschlagen; ein Pull Request aus einem Fork besteht ohne Scan, da seine Läufe weder Secrets noch Variablen bekommen. Jeder Scan wird über den Claude-API-Schlüssel im Secret `ANTHROPIC_API_KEY` abgerechnet.
