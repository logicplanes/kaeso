---
title: KPP-Interna
description: Wie die KPP-Typen und -Codecs gebaut sind, für Mitwirkende an kaeso-kpp und kaeso-codecs.
order: 9
nav: KPP-Interna
---

KPP, das Kaeso Provider Protocol, ist das kanonische Format, das jede Modellanfrage durchläuft. Das Gateway dekodiert, was eine App sendet, nach KPP und kodiert KPP für den Anbieter; die Antwort nimmt denselben Weg zurück. [Formatübersetzung](../../concepts/format-translation.md) beschreibt, was Aufrufer davon sehen; diese Seiten richten sich an alle, die KPP ändern.

## Der Weg einer Anfrage

Eine App sendet eine Anfrage im Format Anthropic Messages, und das Modell wird über OpenAI Chat Completions bedient:

```rust
use kaeso_codecs::{EgressCtx, EncodeCtx, dispatch};
use kaeso_kpp::{DialectId, RequestKind};

let req = dispatch::decode_request(
    DialectId::AnthropicMessages,
    RequestKind::Generate,
    &body,
    &headers,
)?;
req.validate()?;
let mut egress = EgressCtx::new(&req).with_provider("openai");
let outgoing =
    dispatch::encode_request(DialectId::OpenAiChat, &req, &mut egress)?;

let reply = dispatch::decode_response(
    DialectId::OpenAiChat,
    status,
    &reply_headers,
    &reply_body,
    &egress,
)?;
let answer = dispatch::encode_response(
    DialectId::AnthropicMessages,
    &reply,
    &EncodeCtx::for_request(req),
)?;
```

```mermaid
sequenceDiagram
  accTitle: Der Weg einer Anfrage durch KPP
  accDescr: Eine App mit dem Anthropic-SDK sendet eine Messages-Anfrage. Im Gateway dekodiert KPP sie mit dem Messages-Codec, validiert sie und kodiert sie mit dem OpenAI-Chat-Codec, und das Gateway sendet sie an den Anbieter. KPP dekodiert die Antwort des Anbieters mit dem OpenAI-Chat-Codec und kodiert sie mit dem Messages-Codec für die App.
  participant App as App, Anthropic-SDK
  participant Gateway as Gateway, mit KPP
  participant Provider as Anbieter, OpenAI Chat
  App->>Gateway: Messages-Anfrage
  Note over Gateway: decode_request, Messages<br>validate<br>encode_request, OpenAI Chat
  Gateway->>Provider: Chat-Completions-Anfrage
  Provider-->>Gateway: Chat-Completions-Antwort
  Note over Gateway: decode_response, OpenAI Chat<br>encode_response, Messages
  Gateway-->>App: Messages-Antwort
```

1. **Dekodieren.** Der Codec der App liest Body und Header in einen KPP-`Request`. `decode_request` nimmt eine `RequestKind` entgegen, weil sich die Bodies von Anthropics `/v1/messages` und `/v1/messages/count_tokens` ohne den Endpunkt nicht unterscheiden lassen. Was KPP nicht modelliert, wird in `Extras` aufbewahrt, gebunden an den Dialekt, aus dem es kam.
2. **Validieren.** `validate()` prüft, was jeder Dialekt braucht, etwa ein Modell, Nachrichten mit Inhalt, eindeutige Tool-Aufruf-IDs und Tool-Namen und eine `tool_choice`, die ein definiertes Tool nennt.
3. **Prüfen und kodieren.** `encode_request` führt zuerst `check()` des Ziels aus, das mit `Unsupported` ablehnt, was das Ziel nicht ausdrücken kann, bevor irgendetwas gesendet wird ([Formatwechsel](cross-format.md)). Danach schreibt es die Anfrage an den Anbieter. `EgressCtx` trägt, was das Gateway über das Ziel weiß: Art der Anfrage und Stream-Modus, den Anbieter und ob das Modell Reasoning beherrscht oder adaptives Thinking hat. Der Encoder ergänzt die Tool-IDs und -Namen, die er umschreiben musste.
4. **Die Antwort dekodieren.** Der Codec des Anbieters liest die Antwort nach KPP und übersetzt umgeschriebene Tool-IDs und -Namen über `EgressCtx` zurück.
5. **Die Antwort kodieren.** Der Codec der App schreibt die Antwort im Format der App. `EncodeCtx` trägt die dekodierte Anfrage der App, weil OpenAI Responses Anfragefelder in seiner Antwort wiederholt, und ein `created_at`, weil ein Sans-IO-Encoder eine deterministische Uhr braucht.

Streams nehmen denselben Weg mit `dispatch::stream_decoder` und `dispatch::stream_encoder`, Fehler mit `dispatch::decode_error` und `dispatch::encode_error`. Das Gateway erfährt beide Dialekte erst pro Anfrage, daher bietet `dispatch` jede Codec-Funktion mit einer `DialectId` an; ein Dialekt ohne Codec ergibt `Unsupported`.

`Codec` selbst ist ein versiegelter Trait aus assoziierten Funktionen, die zur Compile-Zeit gewählt werden: Anfragen, Antworten, Fehler, Stream-Decoder und -Encoder sowie Modelllisten, für beide Seiten des Gateways. Auf der Ingress-Seite spricht eine App das Format mit Kaeso; auf der Egress-Seite spricht Kaeso es mit einem Anbieter.

## Crates und Module

| Crate | Inhalt |
| --- | --- |
| `kaeso-kpp` | Nur die KPP-Typen: Anfragen, Antworten, Stream-Events, Fehler, Token-Zählungen, Embeddings, Rerankings, Entscheidungen und Modelllisten, mit `validate()` und `required_capabilities()`. Keine Codec-Logik, kein I/O. |
| `kaeso-codecs` | Ein Sans-IO-Codec pro API-Format, im Code Dialekt genannt (`DialectId`), und die Bausteine, die sie teilen. Ein Codec macht aus Bytes KPP-Werte und aus KPP-Werten Bytes; Streams werden Chunk für Chunk eingespeist und erzeugen Events. |

Beide Crates sind auf crates.io veröffentlicht. Ihr Bibliothekscode darf nur von `serde`, `serde_json`, `bytes`, `thiserror`, `indexmap`, `base64` und `mime` abhängen, und `cargo deny` verbietet ihnen `tokio`, `reqwest`, `hyper` und `axum` ([Abhängigkeit hinzufügen](../contributing.md#abhängigkeit-hinzufügen)).

| Modul | Dialekt |
| --- | --- |
| `anthropic_messages` | Anthropic Messages (`/v1/messages`, `/v1/messages/count_tokens`) |
| `openai_chat` | OpenAI Chat Completions (`/v1/chat/completions`) |
| `openai_responses` | OpenAI Responses (`/v1/responses`, `/v1/responses/input_tokens`) |
| `openai_embeddings` | OpenAI Embeddings (`/v1/embeddings`) |
| `openai_models` | Die OpenAI Models API, die sich die drei OpenAI-Codecs teilen |
| `gemini` | Die Gemini API (`{models}/{model}:generateContent`, `:streamGenerateContent`, `:countTokens` und die Modellliste) |
| `gemini_embeddings` | Gemini-Embeddings (`{models}/{model}:embedContent`, `:batchEmbedContents`) |
| `bedrock_converse` | Die Converse-API von Amazon Bedrock (`/model/{modelId}/converse`, `/converse-stream`), nur ausgehend ([Amazon Bedrock Converse](bedrock-converse.md)) |
| `openai_images` | OpenAI Images (`/v1/images/generations`, `/v1/images/edits`, `/v1/images/variations`) und die Anbieter, die eine Form davon sprechen ([OpenAI Images](openai-images.md)) |
| `minimax_images` | Bildgenerierung von MiniMax (`/v1/image_generation`) ([MiniMax Images](minimax-images.md)) |
| `openai_speech` | Speech von OpenAI (`/v1/audio/speech`) und die Anbieter, die eine Form davon sprechen ([OpenAI Speech](openai-speech.md)) |
| `openai_transcriptions` | Transkriptionen und Übersetzungen von OpenAI und die Anbieter, die eine Form davon sprechen ([OpenAI Transcriptions](openai-transcriptions.md)) |
| `minimax_speech` | Text to Speech von MiniMax (`/v1/t2a_v2`) ([MiniMax Speech](minimax-speech.md)) |
| `elevenlabs` | Die Endpunkte von ElevenLabs zum Erzeugen, Transkribieren, für Videos und zum Auflisten ([ElevenLabs](elevenlabs.md)) |
| `openai_videos` | Die Videos API von OpenAI (`/v1/videos`) und die Form von Together AI ([OpenAI Videos](openai-videos.md)) |
| `openai_realtime` | Die Ereignisse der Realtime-API von OpenAI über WebSocket, gelesen, aber nicht übersetzt ([OpenAI Realtime](openai-realtime.md)) |
| `xai_videos` | Die Video-API von SpaceX ([SpaceX Videos](xai-videos.md)) |
| `minimax_videos` | Die Video-APIs Hailuo und H3 von MiniMax ([MiniMax Videos](minimax-videos.md)) |
| `zai_videos` | Die CogVideoX-API von Z.ai ([Z.ai Videos](zai-videos.md)) |
| `openrouter_videos` | Die Videoerzeugungs-API von OpenRouter ([OpenRouter Videos](openrouter-videos.md)) |
| `veo` | Die lang laufenden Vorgänge von Veo auf Gemini Enterprise Agent Platform ([Veo](veo.md)) |
| `gemini_interactions` | Die Videojobs von Gemini Omni in der Interactions API von Google AI Studio und Gemini Enterprise Agent Platform ([Gemini Interactions](gemini-interactions.md)) |
| `dashscope` | Die DashScope-API von QwenCloud: Bilder, Sprachausgabe, Transkription und Videosynthese der Wan-Modelle ([DashScope](dashscope.md)) |
| `fal` | Die Queue von fal: Bilder und Videojobs der Modelle, die Kaeso abbildet ([fal](fal.md)) |
| `deepgram` | Speech to Text von Deepgram für aufgezeichnetes Audio (`/v1/listen`) und Aura-Text-to-Speech (`/v1/speak`) ([Deepgram](deepgram.md)) |
| `system_one` | Die System-One-API von TypeSafe (`/v1/systemone`) und die Anbieter, die eine Form davon sprechen ([System One](system-one.md)) |
| `openai_decisions` | Die Decisions-API von OpenAI (`/v1/decisions`) ([OpenAI Decisions](openai-decisions.md)) |
| `gemini_decisions` | Die Decisions-API von Gemini (`/v1beta/decisions`) ([Gemini Decisions](gemini-decisions.md)) |
| `cohere_rerank` | Das Rerank-Format von Cohere (`/v1/rerank`, `/v2/rerank`) ([Cohere Rerank](cohere-rerank.md)) |
| `jina_rerank` | Das Rerank-Format von Jina AI, als das eines Anbieters ([Jina Rerank](jina-rerank.md)) |
| `assemblyai` | Transkription über die Sync API von AssemblyAI ([AssemblyAI](assemblyai.md)) |
| `voyage_rerank` | Das Rerank-Format von Voyage AI, als das eines Anbieters ([Voyage Rerank](voyage-rerank.md)) |
| `replicate` | Die Predictions von Replicate: Bilder und Videojobs der Modelle, die Kaeso abbildet ([Replicate](replicate.md)) |
| `cartesia` | Sonic-Sprachausgabe und Ink-Batch-Transkription von Cartesia ([Cartesia](cartesia.md)) |
| `multipart` | Der begrenzte Leser und Schreiber für `multipart/form-data` von Bild-, Audio- und Video-Uploads und der Bildteile von System One |

| Gemeinsames Modul | Aufgabe |
| --- | --- |
| `codec` | Der Trait `Codec`, `EgressCtx` und `EncodeCtx` |
| `dispatch` | Die Codec-Funktionen, zur Laufzeit nach `DialectId` gewählt |
| `wire` | serde-Bausteine für verlustfreie Wire-Structs ([Wire-Structs](codec-design.md#wire-structs)) |
| `sse` | Parser und Writer für Event-Streams ([Server-sent Events](codec-design.md#server-sent-events)) |
| `limits` | Wie viele Nachrichten, Blöcke, Werkzeuge, Embedding-Eingaben und Rerank-Dokumente eine Anfrage höchstens enthält ([Grenzen einer Anfrage](codec-design.md#grenzen-einer-anfrage)) |
| `cross` | Die Regeln für Daten, die den Dialekt wechseln, und die Extras-Allowlist |
| `continuity` | Reasoning, das mit der Unterhaltung mitreist ([Reasoning über Runden hinweg](reasoning.md#reasoning-über-runden-hinweg)) |
| `keepalive` | Frames, die laufende Streams nicht verstummen lassen ([Keepalives](cross-format.md#keepalives)) |
| `models` | Hilfsfunktionen für Modelllisten ([Modelllisten](codec-design.md#modelllisten)) |
| `decisions` | Was die Entscheidungs-Codecs teilen: die Ablehnung, die jeder andere Codec einer Entscheidungs- oder Rerank-Anfrage gibt, die Schlüssel der Fragen in Formaten, die Fragen nach Namen ablegen, und die dokumentierten Formeln für `confidence` |
| `image_size` | Format und Größe eines Bildes, aus seinem Header gelesen, ohne es zu dekodieren ([Bildgrößen](codec-design.md#typen)) |
| `testing` | Vergleich von JSON und SSE, auch für Crates, die die Codecs nutzen |

## Entwurfsprinzipien

- **Zustandslos.** Ein `GenerateRequest` trägt immer die ganze Unterhaltung.
- **Nachrichten aus geordneten Content-Blöcken.** Die Reihenfolge der Blöcke bleibt von Anfang bis Ende erhalten.
- **Roh, wo es auf Bytes ankommt.** Tool-Argumente, JSON-Schemas, unbekannte Blöcke und Zitate sind `RawJson`; opakes Reasoning wird so aufbewahrt, wie es ankam, und mit seinem `Origin` versehen.
- **Semantisch oder Hinweis.** Jedes Feld ist entweder semantisch (ein Ziel muss es einhalten oder mit `Unsupported` ablehnen) oder ein Hinweis (es darf ignoriert werden). [Feldklassen](#feldklassen) listet sie auf.
- **Gebundene Extras.** Was KPP nicht modelliert, wird in `Extras` aufbewahrt, mit dem Dialekt versehen, aus dem es kam, und nur in diesen Dialekt zurückgeschrieben. `fields` sind semantisch: Ein anderer Dialekt lehnt sie ab, außer sie stehen auf der [Allowlist](cross-format.md#extras). `form` ist Darstellung (ein String oder ein Array, `null` oder fehlend, wie Chunks gruppiert waren), und andere Dialekte ignorieren es. Unbekannte Schlüssel verschachtelter Objekte verwenden Schlüsselpfade mit Punkten, etwa `function.x`, daher lässt sich ein Schlüssel, der selbst einen `.` enthält, nicht mitführen ([Wire-Structs](codec-design.md#wire-structs)).
- **Ablehnen vor dem Senden.** `check()` gibt `Unsupported` zurück und nennt das Feature, das ein Ziel nicht ausdrücken kann, bevor irgendetwas gesendet wird.
- **Nichts fällt stillschweigend weg.** Jedes Feld und jeder Block einer eingehenden Payload landet an genau einer Stelle. Das ist ein typisiertes KPP-Feld, einem dialektgebundenen `Extras`-Eintrag, einem `Unknown`-Item oder einem `KppError` der Art `Unsupported`. Ein Match-Arm, der Daten verwirft, ist ein Bug.
- **Additive öffentliche API.** Öffentliche Enums und erweiterbare Structs sind `#[non_exhaustive]`. Enum-Varianten umschließen `#[non_exhaustive]`-Structs mit Konstruktoren (`TextBlock::new`, `Block::text`, …). So können Felder hinzukommen, ohne Code zu brechen, der Werte baut oder matcht. Der `Codec`-Trait ist versiegelt.

KPP-Werte und Fehler werden als Wert zurückgegeben. `KppError` und einige Enum-Varianten sind groß, aber ein Wert wird einmal pro Anfrage gebaut, und Fehler sind der kalte Pfad. Sie zu boxen würde jede Signatur umständlicher machen, daher erlaubt der Workspace `clippy::large_enum_variant` und `clippy::result_large_err`.

Jeder KPP-Typ implementiert `serde` für Logs und Snapshots. Diese JSON-Form ist über Patch-Releases hinweg stabil, aber kein Wire-Format. Ihre Namen stehen in Snake Case und schreiben OpenAI als `openai`, wie `DialectId` (`openai_chat`): `OpaqueKind::OpenAiEncryptedReasoning` ist `openai_encrypted_reasoning`.

## Feldklassen

Jedes KPP-Feld ist entweder semantisch oder ein Hinweis:

- **Semantisch.** Das Ziel muss das Feld einhalten. Kann der Zieldialekt oder das Modell es nicht ausdrücken, gibt `check()` des Codecs `Unsupported` zurück und nennt das Feld, und es wird nichts gesendet.
- **Hinweis.** Das Ziel darf das Feld ignorieren. Der Codec lässt es nur weg, wo das Ziel keine Entsprechung hat; ein Ziel, das einen Hinweis ausdrücken kann, bekommt ihn immer.

### `GenerateRequest`

| Feld | Klasse | Anmerkungen |
| --- | --- | --- |
| `model` | semantisch | Wird vom Gateway vor dem Kodieren aufgelöst. |
| `system` | semantisch | |
| `messages` | semantisch | |
| `tools` (`Function`) | semantisch | Sein `cache` ist ein Hinweis, wie bei Blöcken ([Cache-Hinweise](cross-format.md#cache-hinweise)). |
| `tools` (`Unknown`) | semantisch | Nur im Ursprungsdialekt ausdrückbar. |
| `tool_choice` | semantisch | `Unknown` nur im Ursprungsdialekt ausdrückbar. |
| `parallel_tool_calls` | semantisch | |
| `output` | semantisch | `JsonObject` hat bei Anthropic keine Entsprechung und ist `Unsupported`, ohne Nachbildung ([strukturierte Ausgabe](cross-format.md#strukturierte-ausgabe)). |
| `reasoning.mode`, `.effort`, `.budget_tokens` | semantisch | Aufwand und Budget werden nach der Tabelle unter [Aufwand und Budget](reasoning.md#aufwand-und-budget) ineinander umgerechnet. Das Gateway lässt eine Aufwandsstufe für ein Modell ohne Aufwandsstufen weg, ebenso adaptives Denken für ein Modell, das kein Reasoning nutzt ([Modelle ohne Aufwandsstufen](reasoning.md#modelle-ohne-aufwandsstufen)). |
| `reasoning.summary` | Hinweis | Steuert nur, ob Zusammenfassungen zurückkommen. Anthropic: `thinking.display: "summarized"` ([lesbares Reasoning und Zusammenfassungen](reasoning.md#lesbares-reasoning-und-zusammenfassungen)). |
| `reasoning.include_encrypted` | Hinweis | Steuert nur, ob verschlüsseltes Reasoning zurückkommt; nur OpenAI Responses ([lesbares Reasoning und Zusammenfassungen](reasoning.md#lesbares-reasoning-und-zusammenfassungen)). |
| `sampling.max_output_tokens` | semantisch | |
| `sampling.temperature`, `.top_p` | semantisch | Ihre Schreibweise (`1` oder `1.0`) ist Form und bleibt nur innerhalb des Dialekts erhalten ([Sampling](sampling.md)). |
| `sampling.top_k` | Hinweis | Geht an Anthropic, Gemini und Anbieter von Chat Completions, die ihn annehmen; anderswo weggelassen und in `kaeso-left-out` genannt ([Top K](sampling.md#top-k)). |
| `sampling.stop` | semantisch | OpenAI Chat Completions nimmt höchstens vier; OpenAI Responses hat keine und gibt `Unsupported` zurück ([Sampling](sampling.md)). |
| `sampling.seed` | semantisch | Nur OpenAI Chat Completions; anderswo `Unsupported` ([Sampling](sampling.md)). |
| `sampling.frequency_penalty`, `.presence_penalty` | semantisch | OpenAI Chat Completions und Gemini; anderswo `Unsupported`, außer `0`, das nichts verlangt und weggelassen wird ([neutrale Werte](sampling.md#neutrale-werte)). |
| `user` | Hinweis | Eine Endbenutzer-ID zur Missbrauchsüberwachung; sie ändert nie die Ausgabe. Ein Anbieter, dessen Chat-Profil kein Feld für den Endbenutzer hat, erhält keine, auch nicht das `user` einer Chat-App neben `safety_identifier` ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)). |
| `stream` | semantisch | |
| `output_modalities`, `audio_output.voice`, `.format` | semantisch | Nur Chat Completions und Gemini schreiben Audio, nur Gemini Bilder; Stimmen gehen nur an ein Ziel über, das sie nennt, und Formate werden nie umkodiert ([Audio- und Bildantworten](media.md#audio--und-bildantworten)). |
| `extras.fields` | semantisch | Wird nur in den Ursprungsdialekt zurückgeschrieben; anderswo `Unsupported`, außer das Feld steht auf der [Extras-Allowlist](cross-format.md#extras). |
| `extras.form` | Hinweis | Form-Markierungen für die Darstellung; andere Dialekte ignorieren sie. |

### `Message`

| Feld | Klasse | Anmerkungen |
| --- | --- | --- |
| `role` | semantisch | Eine `System`-Nachricht nach dem Beginn der Unterhaltung wird für Anthropic Teil der nächsten Benutzerrunde, außer die Anfrage kam aus Anthropic Messages ([Systemnachrichten](cross-format.md#systemnachrichten)). |
| `blocks` | semantisch | Die Reihenfolge der Blöcke bleibt erhalten. |
| `extras` | wie bei der Anfrage | |

### `Block`

| Variante / Feld | Klasse | Anmerkungen |
| --- | --- | --- |
| `Text.text` | semantisch | |
| `Text.citations` | semantisch | Roh und an den Ursprung gebunden; ein anderer Dialekt bekommt `Unsupported`. |
| `Text.cache`, `Image.cache`, `Document.cache`, `Audio.cache`, `Video.cache`, `ToolCall.cache`, `ToolResult.cache` | Hinweis | Für OpenAI weggelassen, weil OpenAI selbst cacht ([Cache-Hinweise](cross-format.md#cache-hinweise)). |
| `Image.source` | semantisch | Eine `FileId` funktioniert nur beim Anbieter, der sie ausgegeben hat ([Dateien](cross-format.md#dateien)). OpenAI Chat Completions nimmt Bilder nur als URL oder Base64. |
| `Document.source` | semantisch | Textquellen nur für Anthropic. OpenAI Chat Completions lehnt auch URL-Quellen ab. |
| `Audio.transcript` | semantisch | Als Text des Assistenten gesendet, wo das Ziel das Audio selbst nicht nimmt ([Audio- und Bildantworten](media.md#audio--und-bildantworten)). |
| `Audio.source`, `Video.source` | semantisch | Jedes Ziel nimmt, was seine Dokumentation nennt, oder lehnt es ab ([Audio und Video](media.md#audio-und-video)). |
| `Document.title`, `.context` | semantisch | Nur Anthropic; für OpenAI `Unsupported`. |
| `Document.citations` | semantisch | Nur Anthropic; für OpenAI `Unsupported`, da OpenAI keine Dokumente zitieren kann. |
| `ToolCall.*` | semantisch | IDs und Namen bleiben erhalten; lehnt ein Ziel einen Wert wegen seiner Zeichen oder seiner Länge ab, wird er deterministisch umgeschrieben und auf dem Rückweg zurückübersetzt. |
| `ToolResult.call_id`, `.content` | semantisch | |
| `ToolResult.is_error` | Hinweis für Ziele ohne Fehler-Flag | Für OpenAI Chat und Responses weggelassen; der Inhalt trägt den Fehlertext ([Tool-Fehler](cross-format.md#tool-fehler)). |
| `Reasoning.summary`, `.text` | Hinweis | Lesbares Reasoning wird in der Anfrage eines anderen Dialekts weggelassen ([Reasoning](reasoning.md)). In Antworten wird es zusammen mit dem Originalblock in einem [Reasoning-Blob](reasoning.md#reasoning-blobs) gezeigt. |
| `Reasoning.opaque` | semantisch für den Ursprung | Wird Byte für Byte an Ursprungsdialekt und -anbieter zurückgespielt; nie anderswohin gesendet, dort fällt der ganze Block weg ([Reasoning](reasoning.md)). |
| `Reasoning.origin` | — | Entscheidet über das Zurückspielen ([Reasoning](reasoning.md)). Ein Anthropic-`thinking`-Block ohne Signatur geht nur an Anthropic zurück, wenn er aus Anthropic Messages gelesen wurde. |
| `Refusal.text` | semantisch | Anthropic hat keinen Verweigerungsblock: in Anfragen dorthin `Unsupported`, in Antworten an Anthropic-Apps ein Textblock. |
| `Unknown` | semantisch | Nur im Ursprungsdialekt. Eine `function`-Nachricht von OpenAI Chat wird vollständig als ein solcher Block aufbewahrt ([Anfragen](cross-format.md#anfragen)). |
| `Json.data` | semantisch | Strukturierte Daten als Teil der Eingabe einer Entscheidung oder der Anweisungen einer Frage; jedes Generierungsformat lehnt sie ab. |
| `extras` jedes Blocks | wie bei der Anfrage | Auf der Allowlist je Blockart freigegeben ([Extras-Allowlist](cross-format.md#extras)). |

### `CacheHint`

| Feld | Klasse | Anmerkungen |
| --- | --- | --- |
| `ttl` | Hinweis | |
| `extras` | Hinweis | Fällt mit dem Hinweis weg. |

### `DecideRequest`

| Feld | Klasse | Anmerkungen |
| --- | --- | --- |
| `model`, `input`, `questions`, `assets` | semantisch | Auf ein Asset verweist sein Schlüssel aus Strings der Eingabe, der Anweisungen oder der Beschreibungen ([System One](system-one.md#bilder)). |
| `Question.name` | semantisch | Optional und darf sich wiederholen, wie im Format von OpenAI. Bleibt, oder `q0`…`qN-1` für jede Frage, wo ein Format die Namen nicht annimmt; die Antwort wird nach Position zurückgelesen. |
| `Question.instructions`, `.kind` | semantisch | |
| `Predicate.when_true`, `.when_false`, `ChoiceOption.value`, `.description`, `Level.label`, `.description` | semantisch | Ein Format ohne Platz dafür schreibt sie, wie auf seiner Abbildungsseite dokumentiert, oder lehnt sie ab. |
| `user` | Hinweis | `safety_identifier` von OpenAI; für System One und Gemini weggelassen und in `kaeso-left-out` genannt. |
| `cache` | Hinweis | `prompt_cache_key` und `prompt_cache_options` von OpenAI; für System One und Gemini weggelassen und in `kaeso-left-out` genannt ([Entscheidungen](decisions-across-formats.md)). |
| `extras` | wie bei `GenerateRequest` | |

### `EmbedRequest`

| Feld | Klasse | Anmerkungen |
| --- | --- | --- |
| `model`, `input`, `dimensions`, `encoding` | semantisch | |
| `user` | Hinweis | |
| `extras` | wie bei `GenerateRequest` | |

### `RerankRequest`

| Feld | Klasse | Anmerkungen |
| --- | --- | --- |
| `model`, `query`, `documents`, `top_n`, `max_tokens_per_doc`, `return_documents` | semantisch | Ein Format ohne Platz für eines davon lehnt es ab oder bildet es ab, wie seine Abbildungsseite sagt ([Cohere Rerank](cohere-rerank.md)). |
| `extras` und die `extras` jedes Dokuments | wie bei `GenerateRequest` | |

### Antworten und Stream-Events

Antworten und Stream-Events fließen von einem Anbieter zu einer App. Sie haben keine Hinweise. Ein Feld, das der Dialekt der App nicht ausdrücken kann, ist entweder ableitbar, etwa ein Stoppgrund, der auf die nächstliegende Entsprechung abgebildet wird, oder es wird für das Zurückspielen im selben Dialekt in den Extras mitgeführt. Die Mapping-Seite jedes Dialekts listet diese Abbildungen auf: [Anthropic Messages](anthropic-messages.md), [OpenAI Chat Completions](openai-chat.md), [OpenAI Responses](openai-responses.md), [OpenAI Embeddings](openai-embeddings.md) und die [Gemini API](gemini.md).

Reasoning erreicht eine App eines anderen Dialekts, wo deren Format es tragen kann, und zwar so verpackt, dass es zurückkommen kann ([Reasoning-Blobs](reasoning.md#reasoning-blobs), `cross::reasoning_reply_policy`). Unbekannte Blöcke erreichen nur Apps ihres eigenen Dialekts. Alles andere bleibt für die App unsichtbar ([Antworten](cross-format.md#antworten), `cross::reply_policy`), in Streams ersetzt durch [Keepalive](cross-format.md#keepalives)-Frames. Das Gateway protokolliert die vollständige KPP-Antwort.

## Codec ändern

1. Legen Sie die echte Payload in `crates/kaeso-codecs/fixtures/<dialect>/` ab, mit einer Herkunftszeile in der `README.md` dieses Ordners ([Fixtures](fixtures.md)).
2. Nennen Sie die Quelle jeder Abbildung auf der Mapping-Seite des Dialekts. Die Quellen sind die [OpenAPI-Spezifikation von OpenAI](https://github.com/openai/openai-openapi), die auf der Seite [Anthropic Messages](anthropic-messages.md) genannte OpenAPI-Spezifikation von Anthropic, das auf der Seite [Gemini API](gemini.md) genannte Discovery-Dokument der Gemini API, die Typen der offiziellen SDKs ([openai-python](https://github.com/openai/openai-python), [anthropic-sdk-python](https://github.com/anthropics/anthropic-sdk-python), [google-genai](https://github.com/googleapis/python-genai)) und die Dokumentation der Anbieter. Wo sie mehrdeutig sind, wählen Sie `Unsupported` und eröffnen ein Issue.
3. Schreiben Sie einen fehlschlagenden Test, dann den Code. Jedes Wire-Feld wird auf ein typisiertes KPP-Feld, einen an den Ursprung gebundenen `Extras`-Eintrag, ein `Unknown`-Item oder einen `Unsupported`-Fehler abgebildet.
4. Aktualisieren Sie die Mapping-Seite des Dialekts in allen drei Sprachen, im selben Pull Request.

Schreiben Sie Fehlermeldungen für die Person, die Kaeso aufgerufen hat: Nennen Sie das Feld, das das Ziel nicht unterstützt, und sagen Sie, was zu tun ist.

## Tests

- `crates/kaeso-kpp/tests/types.rs`: Die KPP-Typen allein: stabile Namen der Fehlerarten und Blöcke, `validate()` und `required_capabilities()` und die JSON-Form von Entscheidungsanfragen und Antworten.
- Fixture-Round-Trips (die `tests`-Module jedes Dialekts): `decode → KPP → encode` reproduziert jede [Fixture](fixtures.md) eines Dialekts als gleichen JSON-Wert (bei Streams als gleiche Event-Folge), bei Streams unter vielen Chunk-Aufteilungen. Fixtures, die abgelehnt werden müssen, scheitern mit dem genannten `Unsupported`-Feature.
- `crates/kaeso-codecs/tests/cross_matrix.rs`: Für jede Generierungs-Fixture von Dialekt A und jeden anderen Dialekt B: Anfragen durchlaufen `decode_A → check_B → encode_B` und müssen sich mit dem Decoder von B wieder dekodieren lassen, ohne dass sich die Unterhaltung ändert; Antworten und Streams durchlaufen `decode_A → encode_B → decode_B` und müssen Text, Verweigerungen und Tool-Aufrufe behalten, auch zurück in A. Anfragen und Antworten zur Token-Zählung wechseln zwischen Anthropic und Responses. Die Ergebnisse sind `insta`-Snapshots.
- `crates/kaeso-codecs/tests/decision_matrix.rs`: Dasselbe für die Entscheidungsformate: Für jede Entscheidungs-Fixture von Format A und jedes andere Format B durchlaufen Anfragen `decode_A → check_B → encode_B → decode_B` und behalten Fragen, Optionen und Eingabe; Antworten durchlaufen `decode_A → encode_B → decode_B` und behalten Antworten, Wahrscheinlichkeiten und Verweigerungen, oder sie werden mit Namen abgelehnt. Die Ergebnisse sind `insta`-Snapshots.
- `crates/kaeso-codecs/tests/dispatch.rs`: `dispatch` dekodiert Anbieterfehler und kodiert Fehler mit einem Status in jedem Dialekt, der Embeddings-Codec lehnt Generierungsantworten ab, und er behält einen Base64-Vektor, wie er empfangen wurde, wenn keine Anfrage eine andere Kodierung verlangt.
- `crates/kaeso-codecs/tests/number_spelling.rs`: `temperature: 1` kommt in Anthropic-, Chat- und Responses-Anfragen als `1` zurück und `1.0` als `1.0`, ein geänderter Wert wird als neuer Wert geschrieben, ein anderer Dialekt bekommt die eigene Schreibweise des Ziels, und Antworten von Responses behalten die Schreibweise der Zahlen, die sie wiedergeben.
- `crates/kaeso-codecs/tests/kpp_proptest.rs`: Zufällige gültige KPP-Anfragen und -Antworten überstehen Kodieren und Dekodieren für jeden Generierungsdialekt, auf der Teilmenge, die jeder Dialekt unterstützt. Zufällige Entscheidungsanfragen und -antworten tun dasselbe für jedes Entscheidungsformat; Wahrscheinlichkeiten werden nie neu normiert, und Antworten behalten ihre Reihenfolge.
- `crates/kaeso-codecs/tests/keepalive.rs`: Alles, was eine App nicht sehen kann, bringt trotzdem regelmäßig Keepalive-Frames auf die Leitung, und für den Parser der App sind die Frames unsichtbar.
- `crates/kaeso-codecs/tests/reasoning_carry.rs`: Reasoning geht an eine App eines anderen Dialekts und kommt in der nächsten Runde Byte für Byte zurück, über Apps für Responses, Anthropic und Chat.
- `crates/kaeso-codecs/tests/responses_on_anthropic.rs`: Apps für OpenAI Responses auf Anthropic-Modellen und Anthropic-Apps auf OpenAI-Modellen: Reasoning-Anfragen, Thinking-Streams in der Event-Reihenfolge von OpenAI und Tool-Schleifen.
- `crates/kaeso-codecs/tests/nesting.rs`: Anthropic-Blöcke `tool_result`, die tiefer als das Limit verschachtelt sind, werden in Anfragen, Antworten und Streams abgelehnt, und eine Verschachtelung bis zum Limit lässt sich weiterhin dekodieren.
- `crates/kaeso-codecs/tests/unknown_frames.rs`: Unbekannte SSE-Frames überstehen in jedem streamenden Dialekt einen Round Trip im selben Dialekt, mit ihrer JSON-Schreibweise, Strings in Anführungszeichen, SSE-Feldern und Kommentaren; Anthropic- und Chat-Streams behalten auch Frames, deren Daten reiner Text sind.
- `e2e/conformance`, bedient von `crates/kpp-conformance`: Die offiziellen Python-SDKs von OpenAI, Anthropic, Google Gen AI und TypeSafe parsen alles, was die Encoder erzeugen ([Tests](../testing.md#sdk-konformität)).
- `fuzz/`: Jeder Decoder nimmt beliebige Bytes an, ohne einen Panic auszulösen, und der SSE-Parser liefert bei jeder Chunk-Aufteilung dieselben Items ([Fuzzing](../testing.md#fuzzing)).

`kaeso_codecs::testing` vergleicht JSON strukturell: Die Reihenfolge der Schlüssel spielt nie eine Rolle, und Zahlen werden exakt so verglichen, wie `serde_json` sie liest, daher unterscheiden sich `1` und `1.0`, während `1e0` und `1.0` dieselbe Zahl sind.

KPP speichert `temperature`, `top_p` und die Penalties als `f64`, daher bewahren die Codecs die Schreibweise selbst. OpenAI Chat Completions und Anthropic Messages führen die als Ganzzahl geschriebenen Schlüssel in der Form-Markierung `integers` der Anfrage. Sie schreiben diese Schlüssel wieder als Ganzzahl, solange der Wert noch ganzzahlig ist.

OpenAI Responses hält eine abweichende Schreibweise als Form-Override fest, der nur gilt, solange der Wert unverändert ist. Ein geänderter Wert wird als neuer Wert geschrieben, und ein anderer Dialekt bekommt die eigene Schreibweise des Ziels (`1.0`).

`testing::sse_diff` vergleicht Streams Item für Item. Es vergleicht den Event-Namen, dann die Daten als JSON oder als Text, wenn sie kein JSON sind, dann die Felder `id`, `retry` und die unbekannten Felder in ihrer Reihenfolge. `ComparableItem::Event.data` ist `None` für einen Frame ohne `data:`-Zeile, und Kommentare werden exakt verglichen.

Verändert ein Pull Request die Ausgabe über Dialekte hinweg, prüfen Sie den Snapshot-Diff: Führen Sie `INSTA_UPDATE=always cargo test -p kaeso-codecs --test cross_matrix` (oder `--test decision_matrix`) aus und lesen Sie die geänderten `.snap`-Dateien, bevor Sie sie committen.

## Nächste Schritte

- [Aufbau der Codecs](codec-design.md): Erfahren Sie, wie Typen, Streams und Wire-Structs jede Übersetzung verlustfrei halten.
- [Formatwechsel](cross-format.md): Schlagen Sie nach, was mit Daten geschieht, die von einem API-Format in ein anderes wechseln, und warum.
- [Reasoning über Formate hinweg](reasoning.md): Schlagen Sie nach, wie Reasoning, seine Einstellungen und seine Signaturen zwischen den Formaten wechseln.
- [Codex-Gespräche über Formate hinweg](codex.md): Schlagen Sie nach, was andere Anbieter von den Tools und Aufrufen eines Codex-Gesprächs bekommen.
- [Sampling über Formate hinweg](sampling.md): Schlagen Sie nach, welche Sampling-Einstellungen jedes Format annimmt und welche Werte Kaeso weglässt.
- [Medien über Formate hinweg](media.md): Schlagen Sie nach, wie Audio, Video und Bilder zwischen den Formaten wechseln, in Anfragen, Antworten und Tool-Ergebnissen.
- [Entscheidungen über Formate hinweg](decisions-across-formats.md): Schlagen Sie nach, wie Entscheidungsanfragen und Antworten zwischen den Entscheidungsformaten wechseln.
- [Gehostete Websuche über Formate hinweg](hosted-web-search.md): Schlagen Sie nach, wie gehostete Websuche-Tools zwischen OpenAI, SpaceX und Anthropic wechseln.
- [Anthropic Messages](anthropic-messages.md): Finden Sie, wohin jedes Feld des Formats Anthropic Messages in KPP gehört.
- [Anthropic Message Batches](anthropic-message-batches.md): Finden Sie, wohin jedes Feld von Anthropics Message-Batches-API gehört.
- [Messages-Anbieter](anthropic-messages-providers.md): Sehen Sie, wie sich der Messages-Codec an jeden Anbieter anpasst, der das Format spricht.
- [Anthropic-Modelllisten](anthropic-models.md): Finden Sie, wohin jedes Feld der Modellliste von Anthropic in KPP gehört.
- [OpenAI Chat Completions](openai-chat.md): Finden Sie, wohin jedes Feld des Formats Chat Completions in KPP gehört.
- [Chat-Completions-Anbieter](openai-chat-providers.md): Sehen Sie, wie sich der Codec an jeden Anbieter anpasst, der Chat Completions spricht.
- [Chat-Completions-Modellhersteller](openai-chat-model-makers.md): Sehen Sie, was die Modellhersteller, die ihre eigenen Modelle bereitstellen, zu Chat Completions ergänzen.
- [Chat-Completions-Inferenz-Clouds](openai-chat-inference-clouds.md): Sehen Sie, was die Inferenz-Clouds offener Modelle zu Chat Completions ergänzen.
- [Chat-Completions-Gateways](openai-chat-gateways.md): Sehen Sie, was die Gateways und Router, die Anfragen an andere Anbieter weitergeben, zu Chat Completions ergänzen.
- [OpenAI Responses](openai-responses.md): Finden Sie, wohin jedes Feld des Formats Responses in KPP gehört.
- [Responses-Anbieter](openai-responses-providers.md): Sehen Sie, wie sich der Responses-Codec an jeden Anbieter anpasst, der das Format spricht.
- [OpenAI Embeddings](openai-embeddings.md): Finden Sie, wohin jedes Feld des Formats Embeddings in KPP gehört.
- [OpenAI-Modelllisten](openai-models.md): Finden Sie, wohin jedes Feld der Modellliste von OpenAI in KPP gehört, für jeden OpenAI-Codec.
- [Gemini API](gemini.md): Finden Sie, wohin jedes Feld der Gemini API in KPP gehört, Embeddings eingeschlossen.
- [Amazon Bedrock Converse](bedrock-converse.md): Sehen Sie, wie Generierungsanfragen auf die Converse-API von Bedrock und ihren binären Stream abgebildet werden.
- [OpenAI Images](openai-images.md): Finden Sie, wohin jedes Feld der Images API von OpenAI in KPP gehört und wie jeder Anbieter es nimmt.
- [MiniMax Images](minimax-images.md): Sehen Sie, wie Bildanfragen auf die Text-zu-Bild-API von MiniMax abgebildet werden.
- [OpenAI Speech](openai-speech.md): Finden Sie, wohin jedes Feld der Speech API von OpenAI in KPP gehört und wie jeder Anbieter es nimmt.
- [MiniMax Speech](minimax-speech.md): Sehen Sie, wie Sprachanfragen auf die Text-to-Speech-API von MiniMax abgebildet werden.
- [OpenAI Transcriptions](openai-transcriptions.md): Finden Sie, wohin jedes Feld der Transkriptions- und Übersetzungs-API von OpenAI in KPP gehört.
- [ElevenLabs](elevenlabs.md): Sehen Sie, wie die Endpunkte von ElevenLabs für Sprache, Sound, Musik, Transkription und Video auf KPP abgebildet werden.
- [OpenAI Videos](openai-videos.md): Finden Sie, wohin jedes Feld der Videos API von OpenAI in KPP gehört.
- [OpenAI Realtime](openai-realtime.md): Sehen Sie, wie Kaeso die Ereignisse der Realtime-API von OpenAI liest.
- [SpaceX Videos](xai-videos.md): Sehen Sie, wie Videojobs auf die Video-API Grok Imagine von SpaceX abgebildet werden.
- [MiniMax Videos](minimax-videos.md): Sehen Sie, wie Videojobs auf die Video-APIs Hailuo und H3 von MiniMax abgebildet werden.
- [Z.ai Videos](zai-videos.md): Sehen Sie, wie Videojobs auf die CogVideoX-API von Z.ai abgebildet werden.
- [OpenRouter Videos](openrouter-videos.md): Sehen Sie, wie Videojobs auf die Videogenerierungs-API von OpenRouter abgebildet werden.
- [Veo](veo.md): Sehen Sie, wie Videojobs auf Veo in Gemini Enterprise Agent Platform abgebildet werden.
- [Gemini Interactions](gemini-interactions.md): Sehen Sie, wie Videojobs von Gemini Omni auf die Interactions API abgebildet werden.
- [DashScope](dashscope.md): Sehen Sie, wie Bilder, Sprache, Transkriptionen und Videojobs auf die DashScope-API von QwenCloud abgebildet werden.
- [fal](fal.md): Sehen Sie, wie Bildanfragen und Videojobs Modell für Modell auf die Queue von fal abgebildet werden.
- [Replicate](replicate.md): Sehen Sie, wie Bildanfragen und Videojobs Modell für Modell auf die Predictions von Replicate abgebildet werden.
- [Deepgram](deepgram.md): Sehen Sie, wie Transkriptionen und Sprache auf die Speech-to-Text- und Aura-APIs von Deepgram abgebildet werden.
- [Cartesia](cartesia.md): Sehen Sie, wie Sprach- und Transkriptionsanfragen auf die API von Cartesia abgebildet werden.
- [AssemblyAI](assemblyai.md): Sehen Sie, wie Transkriptionsanfragen auf die Sync API von AssemblyAI abgebildet werden.
- [System One](system-one.md): Finden Sie, wohin jedes Feld des Entscheidungsformats von TypeSafe in KPP gehört und wie jeder Anbieter es annimmt.
- [OpenAI Decisions](openai-decisions.md): Finden Sie, wohin jedes Feld der Decisions-API von OpenAI in KPP gehört.
- [Gemini Decisions](gemini-decisions.md): Finden Sie, wohin jedes Feld der Decisions-API von Gemini in KPP gehört.
- [Fixtures und Aufzeichnungen](fixtures.md): Legen Sie die echten Payloads an, gegen die die Codecs getestet werden, und zeichnen Sie neue auf.
- [Fixture-Konventionen](fixture-conventions.md): Schlagen Sie die Regeln nach, denen jede konstruierte Fixture folgt.
