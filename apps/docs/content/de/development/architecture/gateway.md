---
title: Gateway
description: Der Anfrageweg, die Crates, die Konfiguration und die Regeln, denen der Rust-Code des Gateways folgt.
order: 1
---

Das Gateway ist der eine Server einer Installation, gebaut aus dem Rust-Workspace in `crates/` zu einem Binary, `kaeso-instance`. Apps rufen es mit den offiziellen SDKs von OpenAI und Anthropic oder mit Googles Gen AI SDK auf, und Konsole und Skripte verwalten es über die Platform API. [Ablauf einer Anfrage](../../concepts/request-flow.md) beschreibt eine Anfrage von außen; diese Seite beschreibt das Innere.

## Der Anfrageweg

Eine Modellanfrage durchläuft immer dieselben Schritte in derselben Reihenfolge:

```mermaid
sequenceDiagram
  accTitle: Der Weg einer Anfrage an die Modell-API
  accDescr: Die Modell-API prüft den Schlüssel, dekodiert die Anfrage mit KPP, löst das Modell auf, prüft die Limits, wählt den Anbieter-Schlüssel, kodiert die Anfrage mit KPP und sendet sie. Sie dekodiert die Antwort und kodiert sie mit KPP für die App, antwortet, verbucht dann die Nutzung in Valkey und PostgreSQL und protokolliert die Anfrage in ClickHouse.
  participant App
  participant Gateway as model_api
  participant KPP
  participant Provider as Anbieter
  participant Stores as Speicher
  App->>Gateway: Anfrage an /v1
  Note over Gateway: Schlüssel prüfen
  Gateway->>KPP: dekodieren
  Note over Gateway: Modell auflösen<br>Limits prüfen<br>Anbieter-Schlüssel wählen
  Gateway->>KPP: kodieren
  Gateway->>Provider: Senden
  Provider-->>Gateway: Antwort
  Gateway->>KPP: dekodieren, kodieren
  Gateway-->>App: Antwort
  Gateway->>Stores: Verbuchen, protokollieren
```

Der Schlüssel, Katalog, Limits und Protokolleinstellungen des Projekts und der Anbieter-Schlüssel, die eine Anfrage braucht, kommen aus dem Speicher. Jeder Eintrag wird aus PostgreSQL geladen, über Valkey mit anderen Instanzen geteilt, das ihnen auch Änderungen meldet, und mindestens alle 30 Sekunden neu geladen. Ein Eintrag, den eine Anfrage in der letzten Stunde gelesen hat, wird im Hintergrund neu geladen, bevor er abläuft, sodass eine Anfrage nach einer Pause nicht auf PostgreSQL wartet (`crates/kaeso-server/src/cache.rs`); diese Aktualisierungen halten auch PostgreSQL-Verbindungen offen, und eine Anfrage schlägt die Einträge ihres Projekts nebeneinander nach, während ihr Body ankommt. Der Job `account_renewal` erneuert die Zugriffstokens von ChatGPT- und Grok-Konten, die in der letzten Woche genutzt wurden, bevor sie fällig werden, sodass keine Anfrage auf den Anmeldedienst des Anbieters wartet (`crates/kaeso-server/src/services/credentials.rs`).

In einem Projekt mit eingeschaltetem [Antwort-Cache](../../console/response-cache.md) schlägt das Gateway die kodierte Anfrage in Valkey nach, bevor es sie sendet. Ein Treffer wird aus seinem versiegelten Eintrag dekodiert und für die App kodiert, ohne den Anbieter (`crates/kaeso-server/src/services/response_cache.rs`).

Die Guardrails, die das Projekt nutzt, prüfen die Anfrage, bevor sie hinausgeht, und die Antwort, bevor die App sie erhält (`services/guardrails`, [Guardrails](../../console/guardrails.md)). Ein Projekt mit mehreren Schlüsseln eines Anbieters zieht sie nach Gewicht, und ein Schlüssel, der abgelehnt wurde, kein Guthaben mehr hat oder ein Rate-Limit erreicht hat, macht eine Weile dem nächsten Platz (`services/key_pool.rs`). Mit eingeschalteten Traces wird jede Anfrage ein OpenTelemetry-Trace mit einem Span für jeden Schritt, der einen Anbieter aufgerufen hat (`services/otel.rs`, [Traces](../../self-hosting/monitoring.md#traces)).

Eine Anfrage an die Platform API authentifiziert sich mit einem Sitzungscookie, einem API-Schlüssel mit Plattformzugriff, einem Plattform-Schlüssel oder dem Access-Token eines Agenten. Jeder Endpunkt prüft dann genau ein Recht, und ein Service ändert PostgreSQL und schreibt ein Audit-Ereignis.

| Code | Wo |
| --- | --- |
| Die Modell-API (`/v1`, `/v1beta` für das Gemini-Format in `model_api/gemini.rs`, das auch die Pfade von Gemini unter `/v1` beantwortet, und `/v2` für die Stimmenliste von ElevenLabs in `model_api/elevenlabs.rs`) | `crates/kaeso-server/src/model_api` |
| Die Platform API (`/platform/v1`) | `crates/kaeso-server/src/platform` |
| Der MCP-Server und seine OAuth-Anmeldung (`/mcp`, `/oauth`) | `crates/kaeso-server/src/mcp` |
| Das MCP-Portal (`/mcp/{project}`) | `crates/kaeso-server/src/portal` |
| SCIM 2.0 (`/platform/v1/orgs/{org}/scim/v2`) | `crates/kaeso-server/src/scim` |
| Was Quellen melden: Anfragen und Tool-Aufrufe, die Clients ohne das Gateway gemacht haben (`/ingest`) | `crates/kaeso-server/src/ingest` |
| Die Services, die beide nutzen | `crates/kaeso-server/src/services` |

## Crates

| Crate | Aufgabe |
| --- | --- |
| `kaeso-instance` | Das Binary: seine Befehlszeile (`serve`, `migrate`, `master-key`, `setup-link`, `user`, `sso`, `config`, `mail`, `kpmr`, `tls`, `healthcheck`, `openapi`), Start und Herunterfahren sowie sein Allokator, mimalloc. Das einzige Crate, das `anyhow` nutzen darf |
| `kaeso-server` | Die Router für `/v1`, `/v1beta`, `/v2`, `/platform/v1`, `/mcp`, Health und Metriken, mit Extraktoren, Fehlerzuordnung, dem OpenAPI-Dokument, CSRF-Prüfungen, Anfrage-IDs und Größenlimits. Außerdem die Services hinter beiden APIs, die Konfiguration, Hintergrund-Jobs und Telemetrie |
| `kaeso-core` | Fachregeln ohne I/O: IDs, Rechte und Rollen, das Schlüsselformat, die Modellauflösung, der Katalog, Fähigkeiten, Limits, Kosten und der Assembler für Stream-Antworten. `data/` enthält die Modelldaten, die jedes Release mitliefert |
| `kaeso-store` | PostgreSQL über sqlx, ClickHouse, die Valkey-Verbindungen (eine für Limitprüfungen und Zähler, zwei für Cache-Einträge und aufbewahrtes Reasoning) mit der Cache-Invalidierung und die Migrationen beider Datenbanken |
| `kaeso-upstream` | Der Transport zu den Anbietern: HTTP-Clients, Auth-Header, Basis-URLs, Timeouts, gestreamte Bodies und Abbruch |
| `kaeso-crypto` | Envelope-Verschlüsselung (AES-256-GCM), der Schlüsselring der Hauptschlüssel, Passwörter, TOTP, die schwärzenden Typen für Geheimnisse die TLS-Einstellungen jeder Verbindung, die Kaeso öffnet, mit hybridem Post-Quanten-Schlüsselaustausch zuerst, und die Prüfung der Ed25519- und ML-DSA-87-Signaturen von KPMR-Katalog und Releases |
| `kaeso-mail` | Der SMTP-Versand und jede E-Mail, in drei Sprachen ([E-Mails](emails.md)) |
| `kaeso-update` | Updates ohne I/O: das Release-Manifest, die Update-Richtlinie, das Protokoll des Updaters und die Gateway-Einstellungen, die ein Release ablehnt, obwohl ein früheres sie annahm ([Updates](updates.md)) |
| `kaeso-mcp` | MCP-Nachrichten ohne I/O: der JSON-RPC-Umschlag, der jedes Mitglied so behält, wie es geschrieben wurde, Protokollversionen, Anfrage-Metadaten, Header-Prüfungen, Fehlercodes und die Namen, die Tools außerhalb von Kaeso tragen |
| `kaeso-updater` | Der optionale Updater, der einzige Teil von Kaeso, der mit Docker spricht ([Updates](updates.md)) |
| `kaeso-testkit` | Nur für Tests: Datenbanken für Entwicklung und Tests, der aus den Fixtures von KPP gebaute Mock-Anbieter und ein Mock-Identitätsanbieter |
| `kaeso-bench` | Der [Gateway-Benchmark](../benchmark.md): das ganze Gateway in einem eigenen Prozess, zwischen echten Clients und dem Mock-Anbieter |
| `kaeso-kpp`, `kaeso-codecs` | Die Typen und Codecs von KPP ([KPP-Interna](../kpp/index.md)) |
| `kpp-conformance` | Der Server hinter der [SDK-Konformität](../testing.md#sdk-konformität) |
| `xtask` | `cargo xtask kpmr` aktualisiert die Modelldaten, und `cargo xtask record` [zeichnet Antworten der Anbieter auf](../kpp/fixtures.md#live-antworten-aufzeichnen) |

Jedes Crate übernimmt Version, Edition und Lints aus der `Cargo.toml` im Wurzelverzeichnis. Nur `kaeso-kpp` und `kaeso-codecs` erscheinen auf crates.io.

## Regeln

Jede Änderung am Gateway folgt diesen Regeln, und Lints und Tests setzen die meisten davon durch.

1. **Wire-Formate gibt es nur in KPP.** Das Gateway parst oder baut nie von Hand JSON von OpenAI, Anthropic oder Gemini; das übernimmt `kaeso_codecs::dispatch`. Eigenes JSON des Gateways sind nur die Platform API und ihr Fehler-Envelope.
2. **Kein Passthrough.** Jede Modellanfrage wird nach KPP dekodiert und neu kodiert, auch wenn App und Anbieter dasselbe Format sprechen.
3. **Wiederholungen und Fallbacks nur, wo sie eingestellt sind.** Ein fehlgeschlagener Aufruf beim Anbieter schlägt fehl, im Format der App, außer die Wiederholungen des Schritts oder des Projekts versuchen ihn nach einem kurzlebigen Fehler erneut, oder die Route eines Alias fällt bei diesem Fehler zurück ([Alias-Routen](../../concepts/alias-routes.md)).
4. **Nie stillschweigend Daten verwerfen.** Was KPP ablehnt (`Unsupported`), geht als Fehler im Format der App zurück, bevor etwas einen Anbieter erreicht. Ein `KppError` wird nie abgefangen und ignoriert.
5. **Keine Panics in Bibliotheks-Crates.** Kein `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, keine panikauslösende Indizierung und kein `unsafe` außerhalb von Tests und dem Start des Binarys. Die Workspace-Lints und `#![forbid(unsafe_code)]` setzen das durch.
6. **Geheimnisse verlassen den Speicher nie ungeschützt.** Anbieter-Schlüssel, Hauptschlüssel, Geheimnisse von API-Schlüsseln, Sitzungs-IDs, Anmelde-Tokens, TOTP-Geheimnisse und Passwörter stecken in schwärzenden Wrapper-Typen. Sie werden nie protokolliert, in Traces geschrieben, ausgegeben, in ClickHouse gespeichert, von einer API zurückgegeben oder in eine Fehlermeldung geschrieben.
7. **Geld ist nie eine Gleitkommazahl.** Nutzen Sie `rust_decimal::Decimal` in Rust, `NUMERIC` in PostgreSQL und `Decimal` in ClickHouse. Die laufenden Ausgabenzähler in Valkey sind ganzzahlige Nano-Dollar, aufgerundet.
8. **Ein Recht pro Endpunkt, jede Änderung auditiert.** Jeder Endpunkt der Platform API prüft genau ein Recht aus `crates/kaeso-core/src/rights/catalogue.rs` ([Rechte](../../concepts/rights.md)), außer `me/*` und `auth/*`. `instance/*` prüft das Admin-Flag der Instanz. Routen werden mit ihrem Recht registriert, sodass eine fehlende Prüfung einen Test scheitern lässt.
9. **Organisationen sind voneinander isoliert.** Jede Abfrage, die Daten einer Organisation liest, filtert nach der Organisation aus dem authentifizierten Kontext, nie allein nach Benutzereingaben.
10. **Migrationen laufen nur vorwärts.** Sie laufen beim Start unter einer Sperre, aus `crates/kaeso-store/migrations/postgres` und `crates/kaeso-store/migrations/clickhouse`. Eine veröffentlichte Datei wird nie geändert, eine Schemaänderung ist also eine neue Datei. Eine Migration, die einen Schritt von Hand braucht, macht das Release zu einem Major-Release.
11. **Das OpenAPI-Dokument wird erzeugt.** Zusammenfassungen und Beschreibungen von Operationen stehen in `#[utoipa::path(summary = …, description = …)]`, Typbeschreibungen in `#[schema(description = …)]` und Beschreibungen von Feldern, Varianten und Query-Parametern in `#[doc = "…"]`. Schreiben Sie das Dokument mit `cargo run -q -p kaeso-instance -- openapi > openapi.json` neu.
12. **Tests sind deterministisch.** Uhren und Zufallsquellen werden injiziert, und nichts schläft, um sich zu synchronisieren; Tests pollen mit Fristen.

## Konfiguration

Jede Einstellung ist eine Zeile der Tabelle in `crates/kaeso-server/src/config/settings.rs`: TOML-Schlüssel, Umgebungsvariable, Typ, Standardwert, ob sie geheim ist, und eine Beschreibung in einem Satz. Anbietereinstellungen sind eine einzige Musterzeile, `providers.<id>.<field>`. Die Tabelle wiederholt sie für jeden Anbieter in `crates/kaeso-core/src/provider.rs` und jedes Feld in `PROVIDER_FIELDS`.

`config/load.rs` führt die Standardwerte, die TOML-Datei aus `KAESO_CONFIG` und die `KAESO_*`-Variablen zusammen, einschließlich der `_FILE`-Variablen für Geheimnisse. Es liest die Datei mit dem Crate `toml`, Dauern wie `30s` oder `1h 30m` mit `config/duration.rs` und Größen mit `config/size.rs`, und jeder Fehler nennt seine Einstellung. Ein leeres `KAESO_CONFIG` gilt als nicht gesetzt. Ein Konfigurations-Crate wie figment wäre eine zweite Quelle der Wahrheit für Schlüssel und Standardwerte.

Tests prüfen, dass jede Variable ihrem Schlüssel folgt und eindeutig zurückführt und dass Variablennamen nicht kollidieren können. Sie prüfen außerdem, dass Pflichteinstellungen und Geheimnisse keinen Standardwert haben und dass `deploy/kaeso.example.toml` jede Einstellung außer den Geheimnissen auf ihren Standardwert setzt. Sie schreiben die Tabelle außerdem in einen geprüften Snapshot. Eine geänderte Einstellung ändert diesen Snapshot, und [Konfiguration](../../self-hosting/configuration.md) wird danach aktualisiert.

## Anbieter-IDs

Eine Anbieter-ID besteht aus Kleinbuchstaben und Ziffern mit einzelnen Bindestrichen dazwischen, `^[a-z0-9]+(-[a-z0-9]+)*$`. Die Regel steht in `ProviderId` und `ID_PATTERN` in `crates/kaeso-core/src/provider.rs`, und jede ID, die ins Gateway gelangt, geht durch sie. Das betrifft Konfigurationsschlüssel und -variablen, Anbieter-Schlüssel und Katalogmodelle in der Platform API, und den Import von KPMR.

Eine Prüfung zur Compile-Zeit stellt sicher, dass jede ID in `PROVIDERS` der Regel folgt. Die CHECK-Constraints von PostgreSQL auf den Spalten `provider` nutzen dasselbe Muster, was ein Store-Test vergleicht. Ein weiterer Test prüft jeden Anbieter im mitgelieferten KPMR-Snapshot.

## Eigene Anbieter

Die eigenen Anbieter einer Organisation liegen in der Tabelle `custom_providers`, eine Zeile pro Organisation und ID. `OrgProviders` in `crates/kaeso-core/src/providers.rs` löst eine ID zu einer `ProviderRef` auf: zuerst der eigene Anbieter der Organisation, dann der eingebaute, sodass ein eingebauter Anbieter, den ein späteres Release unter einer vergebenen ID aufnimmt, nie die Schlüssel dieser Organisation erhält. Der Anfragepfad fragt dafür keine Datenbank ab: Die gecachten `ProjectModels` eines Projekts tragen die eigenen Anbieter seiner Organisation, und jede Änderung an einem vergisst die gecachten Modelle der Projekte der Organisation.

Ein eigener Anbieter spricht den reinen Dialekt, `ChatProfile::OPENAI` für Chat Completions, ohne Meldungen für abgelehnte Schlüssel und ohne Konto-Anmeldung. Seine Aufrufe gehen durch `kaeso_upstream::guard`, dieselbe Adressprüfung, die die OIDC-Discovery nutzt. Der Resolver prüft bei jeder neuen Verbindung jede Adresse, zu der ein Name auflöst, `check_literal` prüft eine IP-Adresse in der URL vor jedem Aufruf, und überwachte Clients nutzen keinen Proxy und einen eigenen Verbindungspool. Metriken kennzeichnen jeden eigenen Anbieter als `custom`; Anfrageprotokolle und Nutzung behalten seine ID.

## Modelldaten

`crates/kaeso-core/data/kpmr.json` ist ein Snapshot des [KPMR](../../kpmr/index.md)-Katalogs im Format 1 für die Anbieter, die Kaeso aufruft, damit eine frische Installation ohne Netzzugang funktioniert. Seine `provider_ids` nennen jeden Anbieter, den KPMR kennt und dessen ID ein eigener Anbieter nicht nehmen darf. Die `README.md` des Ordners hält Revision, Erstellungszeitpunkt bei KPMR und SHA-256 des Snapshots fest.

`kaeso_core::kpmr` liest einen Katalog: Es prüft das Format, behält die Anbieter, die Kaeso aufruft, überspringt ein Modell, das sich nicht lesen lässt oder in einer anderen Einheit bepreist ist, und prüft die Ed25519-Signatur gegen die vertrauenswürdigen Schlüssel. `Fields::from_kpmr` macht aus einem Modell Katalogfelder. KPMR schreibt eine Modalitätenliste, die es nicht kennt, leer; deshalb gilt ein leeres `modalities.input` oder `modalities.output` als unbekannt, wie ein fehlendes, außer der Ausgabe eines Modells der Art `decision`. Die Fähigkeitsprüfung lehnt keine Ein- oder Ausgabe ab, die eine unbekannte Liste erlauben könnte, und der Anbieter antwortet. Neben Namen, Preisen, Limits und Fähigkeiten liefert KPMR diese:

| Feld | Aus | Bedeutung |
| --- | --- | --- |
| `adaptive_thinking` | `reasoning.adaptive_thinking` | Anthropic-Modelle: ob das Modell `thinking: {type: "adaptive"}` annimmt. Bei `false` macht KPP aus einer Aufwandsstufe eines anderen Formats ein Thinking-Budget |
| `thinking_binding` | `reasoning.thinking_binding` | `true` für ein Anthropic-Modell, das einen wiedergegebenen Thinking-Block mit der Unterhaltung abgleicht, die ihn erzeugt hat (Preserved Thinking, etwa Claude Fable 5.1, Opus 5.5, Sonnet 5.5 und Haiku 5.5). Bei einem solchen Modell bitten eine Anfrage aus einem anderen Format, die Claudes Thinking wiedergibt, und die Anfrage einer Anthropic-Messages-App, deren Verlauf ein Tool aufruft, das sie nicht mehr deklariert, oder deren Thinking Claude abgelehnt hat, weil sich davor etwas geändert hat, Anthropic, einen Block zu verwerfen, dessen Unterhaltung sich geändert hat ([Anthropic Messages](../kpp/anthropic-messages.md)). Es wirkt nur mit adaptivem Thinking, das `block_binding` braucht. Fehlt es, prüft das Modell nicht |
| `forced_tool_choice` | `capabilities.forced_tool_choice` | `false` für ein Modell, das eine erzwungene Tool-Wahl ablehnt (Anthropics `tool_choice` `any` oder `tool`), sodass das Gateway `required`, `any` oder ein benanntes Tool ablehnt, bevor es den Anbieter aufruft. Fehlt es, nimmt das Modell eine an |
| `efforts` | `reasoning.efforts` | Die Aufwandsstufen, die das Modell unterstützt; Stufen, die diese Version nicht kennt, fallen weg |
| `egress_dialect` | `gateway.egress_dialect` | Das Format, das Kaeso sendet: einer der Dialekte des Anbieters, standardmäßig sein Generierungsdialekt (`openai_responses` für OpenAI). Ein Modell der Art `embedding` wird als Embeddings gesendet, wenn sein Anbieter dieses Format hat. Ohne ihn geht eine Generierung oder Token-Zählung in einem Dialekt, den der Anbieter in `Provider::native` für das Modell führt, im eigenen Dialekt der App (`pipeline::native_egress`) |
| `cache_write_1h_price` | `pricing.cache_write_1h` | Der Preis eines Cache-Schreibvorgangs für eine Stunde; fehlt er oder setzt eine Anpassung den Eingabepreis, gilt das Doppelte des Eingabepreises |
| `price_tiers` | `pricing.tiers` | Preise für lange Prompts: Die Preise einer Stufe gelten für jedes Token einer Anfrage samt Ausgabe, wenn ihr Prompt samt gecachter Token länger als `context_above` Token ist. `kaeso_core::cost::prices_for_prompt` wählt die höchste Stufe, die der Prompt überschreitet; ein Preis, den die Stufe offenlässt, ist der Grundpreis, und ihr Ein-Stunden-Cache-Schreibpreis ist das Doppelte ihres Eingabepreises, sofern keiner von Hand gesetzt ist. Eine Anpassung, die den Eingabe-, Ausgabe-, Cache-Lese- oder Cache-Schreibpreis ohne Stufen setzt, verwirft die von KPMR, und eine KPMR-Stufe, die sich nicht lesen lässt, wird allein übersprungen |
| `input_image_price`, `output_image_price`, `cache_read_image_price` | `pricing.input_image`, `pricing.output_image`, `pricing.cache_read_image` | Preise pro Million Bild-Token. Bild-Token sind der Anteil an Eingabe, Ausgabe oder Cache-Lesevorgängen einer Anfrage, den der Anbieter als Bilder meldet (`Usage::input_image_tokens` und verwandte Felder); sie kosten diese Preise, ohne sie den Eingabe-, Ausgabe- oder Cache-Lesepreis. Mit einem Preis für Bildausgabe ist `output_price` der Preis der Textausgabe. Ein Override, der einen Token-Preis ohne Bildpreis setzt, verwirft die von KPMR |
| `input_audio_price`, `output_audio_price`, `cache_read_audio_price` | `pricing.input_audio`, `pricing.output_audio`, `pricing.cache_read_audio` | Preise pro Million Audio-Token: der Anteil an Eingabe, Ausgabe und Cache-Lesen, den der Anbieter als Audio meldet (`Usage::input_audio_tokens`, `output_audio_tokens`, `cache_read_audio_tokens`), etwa das Audio eines Transkriptionsmodells oder die Sprache von `gpt-4o-mini-tts`; ohne sie der Eingabe-, Ausgabe- und Cache-Lesepreis. Ein Override, der einen Token-Preis ohne Audiopreis setzt, verwirft die von KPMR |
| `reasoning_price` | `pricing.reasoning` | Der Preis pro Million Reasoning-Token: der Anteil der Ausgabe, den der Anbieter als Reasoning meldet (`Usage::reasoning_tokens`), nach Bild- und Audioausgabe; ohne ihn der Ausgabepreis. Der schlimmste Fall eines Budgets hält die Ausgabe zum teureren der beiden. Ein Override, der einen Token-Preis ohne Reasoning-Preis setzt, verwirft den von KPMR |
| `unit_prices` | `pricing.per_unit` und `pricing.per_unit_strict` | Preise pro Bild, Megapixel, Sekunde, Minute, Stunde, Million Zeichen, Video oder Million Video-Token, der Eingabe (`input`), der Ausgabe (`output`) oder einer Echtzeitsitzung (`session`), für die Anfragen, deren `size`, `quality`, `resolution`, `audio` (Video mit Ton), `duration` (die Länge eines Videos in Sekunden), `mode`, `style`, `voice_control`, `input_video`, `max_pixels` (ein Bild bis zu so vielen Pixeln) und `duration_above` (Clips länger als so viele Sekunden) passen; `minimum_seconds` ist das Mindeste, was eine Anfrage kostet, etwa die 10 Sekunden von Groq. Sprache zählt ihre Zeichen, ein Transkript die Länge seines Audios, ein Klang oder Musik ihre Länge, ein Videojob die Video-Token, die sein Anbieter meldet, eine Echtzeitsitzung ihre Länge. `kaeso_core::cost::media_cost` multipliziert sie mit den `MediaUnits` einer Anfrage und addiert sie zu ihren Token-Kosten. Von den Preisen, deren bekannte Bedingungen passen, nimmt es den, der am meisten passt, dann den engsten Bereich; für eine Bedingung, die die Anfrage nicht nennt, den niedrigsten unter denen, die zum Rest am meisten passen. `mode`, `style`, Stimmen und `sound` von Kling kommen aus den Extras der Anfrage (`kaeso_core::cost::video_settings`, `image_style`). Ein Override, der einen Token-Preis ohne Preise pro Einheit setzt, verwirft die von KPMR, und ein Preis pro Einheit aus `per_unit`, der sich nicht lesen lässt, wird allein übersprungen; einer aus `per_unit_strict` mit einem Feld oder einer Einheit, die Kaeso nicht kennt, verwirft diese ganze Liste ([strikte Preise je Einheit](../../kpmr/catalogue.md#strikte-preise-je-einheit)). Ein Preis mit `per = "search"` ist die Gebühr pro Websuche, die der Anbieter ausgeführt hat (`Usage::web_searches`), etwa 0,01 $ bei Anthropic und OpenAI; eine Antwort mit Suchen ohne diesen Preis wird mit teils unbekannten Kosten protokolliert. Ein Preis mit `per = "query"`, nur der `input`, ist der Preis einer Rerank-Anfrage pro Abfrage (`MediaUnits::queries`): die Sucheinheiten, die die Antwort meldet, sonst `cost::rerank_queries`, eine je 100 Dokumente bei den Anbietern, die so abrechnen, und sonst eine pro Anfrage. Megapixel der `input` sind die, die die Header der hochgeladenen Bilder einer Anfrage angeben (`cost::input_pixels`); ein verlinktes Bild lässt sie unbekannt, sodass die Kosten teils unbekannt sind und der schlimmste Fall eines Budgets unbegrenzt ist. |
| `decisions` | `kind`, `decisions` | Was ein Entscheidungsmodell beantwortet: `only` für KPMRs Art `decision`, dann `question_types`, `max_questions`, `max_options`, `max_levels` und `max_images`. Entscheidungen folgen nicht `egress_dialect`: Die Tabelle `Provider.decisions` jedes Anbieters nennt das Format und das Profil, in dem er sie annimmt, wie `images` und `videos` für Medien, daher ist `gpt-6-luna` unter einer ID Chat- und Entscheidungsmodell |
| `lifecycle` | `lifecycle` | Wann der Anbieter die Abschaltung des Modells angekündigt hat, es abkündigt und abschaltet, und sein Ersatz; der Job `model_lifecycle` und die Konsole bei auslaufenden Modellen lesen es ([Modell-Lebenszyklus](../../concepts/model-lifecycle.md#was-kpmr-veröffentlicht)) |

Der Wert eines Katalogeintrags ist sein Override, sonst der von KPMR. Sofern `KAESO_KPMR_SYNC` nicht `false` ist, prüft der Job `kpmr_sync` jede Minute, ob das Gateway KPMR wieder fragen muss, nach `KAESO_KPMR_INTERVAL` oder `refresh_seconds` des Katalogs. Er sendet das gespeicherte ETag, nimmt `304` als unverändert, lehnt einen Katalog ab, den kein vertrauenswürdiger Schlüssel signiert hat, und speichert das Ergebnis mit seinem ETag in PostgreSQL. Ein `503` oder `429` mit `Retry-After` lässt die Schleife des Jobs ihn nach dieser Zeit erneut ausführen (`JobError::retry_in`), und auf ein `400` zum Anbieterfilter fragt er einmal ohne ihn. Andere Instanzen laden es über Valkey neu. Beim Start gewinnt der neuere von gespeichertem und eingebautem Snapshot. Daten, die ein Release mit weniger Anbietern oder Feldern gespeichert hat, erhalten die fehlenden Anbieter aus dem eingebauten Snapshot und werden sofort neu abgerufen, auch wenn sich KPMR nicht geändert hat.

Aktualisieren Sie den Snapshot vor einem Release:

```bash
cargo xtask kpmr
```

Die Aufgabe lädt `https://kpmr.kaeso.app/v1/catalogue` für die Anbieter herunter, die Kaeso aufruft, prüft die Signatur gegen den eingebauten Schlüssel und prüft, dass das Gateway jedes Modell liest. `--url` oder `KPMR_URL` ändert die Adresse, und `--public-keys` oder `KPMR_PUBLIC_KEYS` vertraut weiteren Schlüsseln. Danach schreibt sie den Katalog genau so, wie KPMR ihn gesendet hat, und die Tabelle in `crates/kaeso-core/data/README.md`, und ein Test prüft, dass beide übereinstimmen.

## Hintergrund-Jobs

Jedes Gateway führt die Jobs in `crates/kaeso-server/src/jobs/mod.rs` aus, jeden zuerst nach einer zufälligen Wartezeit von bis zu 30 Sekunden und dann in seinem Intervall. Jeder Job nimmt einen Advisory Lock in PostgreSQL, sodass ihn immer nur ein Gateway einer Installation ausführt; die anderen lassen diese Runde aus. `kaeso_job_runs_total` zählt jeden Lauf nach seinem Ergebnis.

| Job | Alle | Was er tut |
| --- | --- | --- |
| `webhooks` | 5 Sekunden | Sendet die fälligen Webhook-Zustellungen ([Webhooks](../../console/webhooks.md)) |
| `log_jobs` | 30 Sekunden | Löscht Zeiträume von Anfrageprotokollen und verkürzt ihre Aufbewahrung in ClickHouse |
| `account_renewal` | 1 Minute | Erneuert die Zugriffstokens von ChatGPT- und Grok-Konten, bevor sie fällig werden |
| `media_jobs` | 1 Minute | Fragt die Anbieter nach gestarteten Videos und Bilderzeugungen, die noch niemand abgerechnet hat, rechnet die beendeten ab und verlängert, was die laufenden von harten Budgets halten ([Videos](../../api/videos.md#kosten-und-logs)) |
| `notifications` | 1 Minute | Sendet um 8:31 Uhr in der Zeitzone der Installation die wartenden Zusammenfassungen, die monatlichen Kostenberichte und die Wochenübersichten ([E-Mails](emails.md#benachrichtigungen)) |
| `mcp_sync` | 1 Minute | Gleicht die Tools jedes MCP-Servers ab, dessen `mcp_servers.sync_interval` verstrichen ist |
| `update_check` | 1 Minute | Sucht nach Releases, wenn eine Prüfung fällig ist, und startet ein automatisches Update ([Updates](updates.md)) |
| `batches` | 5 Minuten | Fragt die Anbieter nach offenen Batches und bucht ihre Nutzung |
| `kpmr_sync` | 1 Minute | Holt die Modelldaten, wenn sie fällig sind ([Modelldaten](#modelldaten)) |
| `exchange_rates` | 5 Minuten | Holt die Referenzkurse der EZB 6 Stunden nach dem letzten erfolgreichen Abruf oder 15 Minuten nach einem fehlgeschlagenen ([Währungen](../../concepts/currencies.md)) |
| `model_lines` | 10 Minuten | Stellt die Modelllinien jedes Projekts nach ihrer Richtlinie auf das neueste Modell des Anbieters um |
| `org_deletion` | 10 Minuten | Löscht die Organisationen, deren Löschung fällig ist |
| `cleanup` | 1 Stunde | Löscht abgelaufene Sitzungen, Tokens und Einladungen, alte Aktivität von Agenten und Webhook-Zustellungen sowie nach 30 Tagen die IDs von Schreibvorgängen der Nutzung und die Einträge zu gespeicherten Antworten, und widerruft ungenutzte Agenten |
| `key_expiry_warnings` | 1 Stunde | Sendet 7 Tage und 1 Tag vor dem Ablauf eines API-Schlüssels oder Plattform-Schlüssels eine E-Mail |
| `model_lifecycle` | 1 Stunde | Sendet Ankündigungen und Warnungen zur Abschaltung von Modellen und stellt am Tag der Abschaltung auf den Ersatz um oder fügt ihn hinzu ([Modell-Lebenszyklus](../../concepts/model-lifecycle.md)) |

## Nutzung und Anfrageprotokolle

Die Modell-API übergibt jede beendete Anfrage an eine Senke. Sie addiert die Nutzung der Anfrage zu einem Stapel im Speicher, geordnet nach Tag, Projekt, Schlüssel, Mitglied, Modell, Route und dem Anbieter-Schlüssel, der bezahlt hat, und schreibt den Stapel alle 10 Sekunden in `usage_daily` in PostgreSQL. Dieselbe Senke bucht die Limit-Zähler in Valkey, die aus `usage_daily` und dem Stapel neu aufgebaut werden. Ein Neuaufbau wartet auf die Anfragen zwischen dem Addieren zum Stapel und dem Buchen (`limits::Charging`), damit er jede genau einmal zählt. Die Abfrage, die die Summen liest, sagt auch, welche Schreibvorgänge des Gateways darin stecken, und der Neuaufbau addiert die übrigen aus dem Speicher (`usage::Reading`). So zählt auch ein Schreibvorgang genau einmal, der währenddessen endet oder dessen Antwort verloren ging. Eine Anfrage wird unter den Limits gebucht, die an ihrem Ende gelten, oder, wenn sie sich dann nicht lesen lassen, unter denen, mit denen sie begann (`Outcome::limits`); die Zähler jedes anderen Limits, zu dem sie gehören könnte, werden verworfen, bevor sie wieder gelesen werden (`Distrusted`). Die Nutzungsseiten, die `usage`-Endpunkte der Platform API und die Summen der Organisationen für die Instanz lesen nur `usage_daily`.

Jeder Flush ist eine Transaktion unter einer UUID, die `usage_writes` zuerst festhält (`add_usage_once`), mit den daneben gezählten Tool-Aufrufen. Die ID eines Schreibvorgangs steht fest, wenn sein Stapel öffnet: Jeder Shard des Stapels hält sie neben dem, was er zählt, und jeder Flush schließt den offenen Stapel und öffnet den nächsten. Ein Schreibvorgang, der scheitert, weil PostgreSQL nicht verfügbar ist oder kollidiert, behält seine Zeilen und seine ID und läuft zuerst erneut, sodass ein Schreibvorgang, dessen Antwort verloren ging, beim zweiten Mal nichts hinzufügt; ein Stapel, der geschlossen wird, während einer wartet, geht im nächsten Schreibvorgang auf, den noch kein Versuch erreicht hat, sodass zwei Schreibvorgänge warten, nicht einer mehr je Flush. Einen, den PostgreSQL wegen seiner Daten ablehnt, teilt das Gateway in einen Schreibvorgang je Zeile unter IDs auf, die aus der des Stapels abgeleitet sind. Jede Zeile, die ein Shard zählt, geht im selben gesperrten Schritt unter der ID des offenen Stapels auch an das Journal (`services/usage/spool.rs`), und ein Task hängt sie an `journal-<uuid>/<Schreib-ID>.jsonl` im Spool-Ordner an und synchronisiert sie alle 50 Millisekunden; ein Schreibvorgang geht erst nach PostgreSQL, wenn seine Zeilen auf der Festplatte sind, und seine Datei verschwindet, sobald er geschrieben ist. Das Gateway hält die Datei `lock` des Ordners gesperrt (`flock`), solange es läuft, sodass sie frei wird, wie auch immer der Prozess endet. Ein Start liest im Hintergrund die Journale, deren Sperre er bekommt, und zählt die Zeilen jedes Schreibvorgangs zu dem Schreibvorgang zusammen, den sein Gateway genommen hatte, dazu die Dateien, die eine frühere Version beim Herunterfahren geschrieben hat; er entfernt jede Datei, sobald jeder Schreibvorgang aus ihr erledigt ist. Beim Herunterfahren wartet `usage::flush_at_shutdown` auf einen laufenden Schreibvorgang, versucht es dann neben dem letzten Flush der Anfrageprotokolle 10 Sekunden lang erneut und lässt den Rest im Journal.

Der Zählerschlüssel eines Limits mit Umfang enthält diesen Umfang (`Limit::counter`). Ändert sich der Umfang, zählt das Limit auf einem neuen Zähler, neu aufgebaut aus dem, was der neue Umfang verbraucht hat. Reservierungen laufender Anfragen, Jobs und Stapel bleiben unter `Limit::holds`, einem Schlüssel je Limit und Zeitraum. Sie zählen weiter, wenn ein Umfang wächst, und wer sie gemacht hat, gibt sie dort frei.

Die Limits einer Organisation sind eine eigene zwischengespeicherte Liste neben der jedes Projekts, und eine Anfrage zählt gegen die, die ihr Projekt zählen (`Limit::counts`). Ihre Zähler bauen sich aus `usage_daily` über die ganze Organisation neu auf, beschränkt auf ihre Projekte und ihren Umfang.

Derselbe Schreibvorgang schreibt auch `usage_quarter_hours`, nach UTC-Viertelstunde (der Versatz jeder Zeitzone ist ein Vielfaches von 15 Minuten) und ohne den Anbieter-Schlüssel, und die tägliche Bereinigung löscht dessen Zeilen nach 95 Tagen. Das Fenster eines Limits (`Limit::start`, `Limit::instance`) ist ein Kalenderzeitraum in der Zeitzone der Organisation, aufgelöst beim Laden der Limits, oder bei einem rollierenden die letzten Stunden oder Tage in ganzen UTC-Stunden. Ein Fenster, das um Mitternacht UTC beginnt, etwa jedes Tages- und Monatslimit in UTC mit dem Standardbeginn, behält den Zählerschlüssel und den Neuaufbau aus `usage_daily`, die es immer hatte, bis sich seine Zeitzone zum ersten Mal ändert: Danach trägt der Schlüssel eines Fensters, wann sich die Zeitzone zuletzt geändert hat (`Limit::zone_changed`, gepflegt von Triggern auf `organizations` und `instance_settings`), sodass eine zurückkehrende Zeitzone neu zählt. Andere bauen sich aus `usage_quarter_hours` ab dem Beginn des Fensters neu auf, oder ab `usage_quarter_hours_since` und den ganzen Tagen in `usage_daily` davor, wenn das Fenster weiter zurückreicht. Ein rollierender Zähler ist ein Hash aus Stundenfeldern, den die Zulassung summiert und kürzt (`REBUILD_ROLLING` füllt ihn aus `used_by_hour`); seine Reservierungen werden außerdem nach der Stunde geführt, in der sie begannen, sodass die einer Stunde, die das Fenster verlassen hat, nicht mehr zählen, außer die eines Stapels, der gebucht wird, wenn seine Ergebnisse feststehen. Der Schlüssel eines Zählers trägt die Änderung der Zeitzone (`Limit::instance`), Reservierungen bleiben unter dem Fenster allein (`Limit::window`), sodass eine Änderung, die das Fenster an seinem Platz lässt, sie behält. Warnungen solcher Fenster werden in `limit_alerts_sent` nach dem Beginn des Fensters dedupliziert.

Anfrageprotokolle gehen über einen eigenen Puffer an `request_log` und `request_content` in ClickHouse. Ohne `clickhouse.url` ist `AppState::clickhouse` `None`: Das Gateway führt keine ClickHouse-Migrationen aus, startet keinen Protokollschreiber, behält keine Inhalte zum Protokollieren, und die Protokoll-Endpunkte antworten mit `404`. Ein Anfrage-Body im Format Anthropic Messages, Chat Completions, Responses oder Gemini legt jedes Element seiner Historie ab 512 Byte (`system`/`instructions`/`systemInstruction`, jede Nachricht oder jedes Eingabe-Item, jedes Tool) einmal je Projekt in `request_content_part` ab, unter den ersten 16 Byte seines SHA-256, und enthält an seiner Stelle `{"$kaeso_part":"<hash>"}`; `request_parts` zählt sie, und beim Lesen werden sie Byte für Byte wieder eingesetzt. Ein Cache der geschriebenen Hashes je Projekt schreibt einen Teil höchstens einmal pro Stunde erneut, und das Löschen eines Zeitraums behält einen Teil, dessen `last_at` weniger als eine Stunde vor dem Ende des Zeitraums liegt. Bis ein Teil geschrieben ist, teilen sich die Zeilen, die mit ihm warten, eine Kopie, die einmal auf `logs.buffer_size` angerechnet wird; die Stapel des Protokollschreibers umgehen die asynchronen Inserts von ClickHouse, die sie warten ließen. Die ClickHouse-Migration 0007 hat das eigene `usage_daily` von ClickHouse entfernt, als die Nutzung nach PostgreSQL wechselte. Tool-Aufrufe über das MCP-Portal gehen in `tool_calls` und `tool_call_content`.

Ein Videojob überdauert die Anfrage, die ihn startet, deshalb hält die Tabelle `videos` in PostgreSQL jeden: sein Projekt, die Job-ID des Anbieters, den Anbieterschlüssel und die Preise, mit denen er startete, und den zuletzt gesehenen Status. Der Start eines Jobs wird ohne Kosten geloggt. Der erste Abruf oder Download, der den Job enden sieht, setzt `accounted_at` in einem bedingten `UPDATE`, und nur die Anfrage, die es gesetzt hat, übergibt den fertigen Job der Senke; so berechnen gleichzeitige Anfragen ein Video einmal ([Videos-API](../../api/videos.md#kosten-und-logs)). Der Job `media_jobs` fragt einen Tag lang jede Minute nach den nicht abgerechneten; danach fragt er noch einmal und beendet einen Job, der noch läuft oder nach dem er nicht fragen kann, im selben bedingten `UPDATE` als fehlgeschlagen (`end_overdue`), letzteren ohne Einheiten, was `kaeso-cost` als unbekannt liest. ElevenLabs-Bilderzeugungen in `image_generations` funktionieren genauso.

## Laufende Anfragen

Jedes Gateway hält die Anfragen, die es gerade bedient, in `services::running::Running`: 64 Shards einer Map von Anfrage-ID zu Eintrag, jeder hinter einer eigenen Sperre. Eine Anfrage fügt ihren Eintrag beim Eintreffen hinzu, und ihr `Live`-Handle entfernt ihn beim Drop, sodass jeder Ausgang ihn entfernt: eine Antwort, ein Fehler, eine App, die auflegt, ein Herunterfahren oder eine Panic. Das Handle trägt vorher den Status ein, wenn es einen gibt, sonst 499. Der Fortschritt einer Anfrage ist ein einzelner atomarer Schreibvorgang: die Phase, die erste Ausgabe und einmal pro gestreamtem Batch die geschätzten Ausgabe-Tokens. Nur ein gesendeter Versuch nimmt kurz eine Sperre, auf Modell und Anbieter des Eintrags, sodass der Anfragepfad auf keinen Beobachter wartet und pro Token nichts alloziert. Solange eine Konsole zusieht, auf diesem Gateway oder einem anderen, bleibt ein beendeter Eintrag 10 Sekunden, höchstens 128 pro Shard, damit die Konsole seinen Status noch erfährt; sieht niemand zu, hinterlässt eine beendete Anfrage nichts.

`GET …/logs/running` streamt sie als Server-Sent Events. Jeder Stream tickt alle 250 ms, liest die Einträge seines Projekts, wendet die Filter des Anfrageprotokolls an und schreibt nur dann ein Event, wenn sich etwas geändert hat: neue oder geänderte Anfragen vollständig, gewachsene Ausgabe als `progress` und beendete Anfragen mit ihrem Status. Ein Gateway bedient höchstens 256 Streams (`MAX_WATCHERS`). Jeder endet nach zwei Minuten und sofort, wenn das Gateway herunterfährt, sodass Rechte erneut geprüft werden und ein Herunterfahren nie auf einen wartet.

Die Gateways einer Installation teilen ihre laufenden Anfragen über Valkey nur, solange eine Konsole zusieht. Das Gateway der Konsole markiert das Projekt in `live:w:{project}`, einem Hash von Gateway zu Ablaufzeit, den es alle 2 Sekunden erneuert. Alle 500 ms schreibt ein Gateway mit Anfragen in einem Projekt, das ein anderes Gateway beobachtet, diese als sein Feld von `live:r:{project}`. Ein Stream liest die Felder der anderen Gateways alle 500 ms und lässt solche aus, die älter als 2 Sekunden sind. Ohne Valkey sieht eine Konsole die Anfragen ihres eigenen Gateways.

## Protokollierte Antworten

Bei eingeschalteter Inhaltsprotokollierung speichert das Gateway jede Chat-Antwort als serde-JSON von `kaeso_kpp::Response` und eine Bild-, Sprach- oder Transkriptionsantwort als das von `kaeso_kpp::Reply` unter ihrer Art als Format 2, etwa `{"format": 2, "image": {…}}`, in der Spalte `reply` von `request_content` in ClickHouse. Der Log-Inspektor der Konsole zeichnet sie so, wie sie gespeichert ist. Eine Organisation darf Inhalte bis zu 36.500 Tage aufbewahren, also muss jede spätere Konsole eine heute protokollierte Antwort noch lesen können. Medien, die nicht aufbewahrt werden, werden als `{"kaeso_media": {"media_type", "bytes", "reason"}}` anstelle ihres Base64-Texts gespeichert, bei einem Bild mit `width` und `height`; `reason` ist `not_kept` oder `too_large` für eine Datei jenseits der 10 MiB der Anfrage. Aufbewahrte Medien bleiben der Base64-Text, als der sie ankamen.

- **Die erste Form hat kein Versionsfeld.** Snapshots in `crates/kaeso-server/src/services/snapshots/` halten sie für repräsentative Antworten fest, und `logged_replies_keep_the_v0_1_form` schlägt bei einer serde-Änderung an einem KPP-Typ fehl.
- **Eine Änderung dieser Form ist eine Formatänderung.** Ab der ersten Änderung schreibt das Gateway eine Nummer `format` in die Antwort, `2` für die zweite Form. Die Konsole lernt die neue Form und behält ihren Renderer für jede ältere. Die geänderten Snapshots nur zu akzeptieren, reicht nie.
- **Die Konsole liest nur, was sie kennt.** Eine Antwort ohne `format` zeichnet sie mit ihrem aktuellen Renderer, eine Antwort mit einem beliebigen Wert in `format` zeigt sie als gespeichertes JSON mit einem Hinweis (`isKnownReplyForm` in `apps/console/src/features/project/logs/render.ts`).

## Als JSON gespeicherte Einstellungen

Preise, Modell-Overrides, Alias-Routen, Guardrail-Regeln, der Agent-Schutz und die Entscheidungs-API eines eigenen Anbieters liegen als JSON in PostgreSQL. Ein neueres Release kann sie geschrieben haben: nachdem jemand zu diesem zurückgegangen ist und während beide in einem rollierenden Update laufen.

- **Lesen Sie sie mit `kaeso_core::stored::read`,** nicht mit `serde_json::from_value`. Es lässt die Felder weg, die dieses Release nicht kennt, während derselbe Typ sie in der API ablehnt (`deny_unknown_fields`).
- **Schreiben Sie sie mit `stored::keeping` zurück,** das diese Felder in dem behält, was ein Update ändert.
- **Was einschränkt, wofür etwas gilt, wird nie allein weggelassen.** Ein Stückpreis mit einer unbekannten Bedingung fällt ganz weg, also sind die Kosten dafür unbekannt. Dasselbe gilt für ein Feld, das eine Preisstufe einschränkt: Ergänzen Sie dann `known_items` an `price_tiers`, denn heute wird ein unbekanntes Feld einer Stufe weggelassen.
- **Eine Route mit einer unbekannten Regel oder einem unbekannten Schritt lässt sich nicht lesen, aber ihr Alias behält seinen Namen.** `Catalogue::resolve` lehnt ihn ab, damit keine Anfrage am Alias vorbei ein gleichnamiges Modell erreicht. Wer wissen will, welche Aliasse ein Modell nutzen, fragt `ProjectAliases`; es findet die Modelle einer nicht lesbaren Route über die IDs in ihrem JSON.
- **Benennen Sie einen Cache in Valkey um** (`Caches::new`), wenn ein Typ darin ein Feld, eine Regel oder einen Schritt bekommt: Ein älteres Release schreibt seine Einträge ohne sie.
- **Manches JSON wird ganz gelesen oder gar nicht:** die Anfrage eines bereitgestellten Schlüssels, die Scorer, mit denen eine Eval läuft, und der Nutzungs-Spool, der eine eigene Version hat.

## Fehlermeldungen

Die Konsole zeigt die `message` der Platform API unverändert in einem Toast, daher ist jede Meldung ein kurzer Satz:

- Höchstens 90 Zeichen, wie im Code geschrieben, Platzhalter eingeschlossen, und höchstens 120, wenn sie gefüllt sind. Sie endet mit einem Punkt.
- Ein Satz: Verbinden Sie zwei Gedanken mit einem Semikolon (`Your session has ended; sign in again.`) oder lassen Sie den zweiten weg. Keine Abkürzungen wie „e.g.“ und keine Zeilenumbrüche.
- Sagen Sie, was falsch ist, und, wo es passt, was zu tun ist. Nennen Sie Felder als Code-Spans und setzen Sie das Feld in `param`.
- Keine internen Namen wie ClickHouse, Valkey, Konfigurationsschlüssel oder Modulpfade und keine angehängten technischen Details. Protokollieren Sie diese mit `tracing`.
- Interne Ursachen wie `ApiError::internal` und Logzeilen beginnen mit einem Kleinbuchstaben. Meldungen für Menschen beginnen mit einem Großbuchstaben oder einem Code-Span.

`crates/kaeso-server/tests/server/error_copy.rs` durchsucht den Code hinter der Platform API und schlägt bei einer Meldung fehl, die gegen diese Regeln verstößt. Die Integrationstests prüfen jede Antwort, die sie erhalten (`crates/kaeso-server/tests/server/common/copy.rs`). Die Modell-API behält die Fehlerformate ihrer Anbieter, daher gelten diese Regeln für sie nicht.
