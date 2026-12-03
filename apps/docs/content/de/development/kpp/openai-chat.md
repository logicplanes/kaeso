---
title: OpenAI Chat Completions
description: Wie jedes Feld des Formats OpenAI Chat Completions auf KPP abgebildet wird und zurück.
order: 5
nav: OpenAI Chat
---

Schlagen Sie hier jedes Feld des Formats OpenAI Chat Completions nach: wohin es in KPP gehört und woher seine Abbildung stammt. Prüfen Sie es, bevor Sie ändern, wie der Codec das Feld liest oder schreibt.

- **Codec:** `kaeso_codecs::openai_chat::OpenAiChat` (`crates/kaeso-codecs/src/openai_chat/`)
- **Endpunkte:** `POST /v1/chat/completions` (JSON und SSE) und die [Modell-Endpunkte](#modelle), die alle OpenAI-Codecs teilen
- **Fixtures:** `crates/kaeso-codecs/fixtures/openai_chat/`
- **Andere Anbieter:** [Chat-Completions-Anbieter](openai-chat-providers.md) beschreibt, wie sich der Codec an jeden Anbieter dieses Formats anpasst

**Quellen.** Die OpenAPI-Spezifikation von OpenAI im Commit `e95c0fe615f45a19e8878af923a729948445a6bd` (die Schemanamen unten), die [Referenz zum Erstellen](https://developers.openai.com/api/reference/resources/chat/subresources/completions/methods/create), die [Referenz der Streaming-Events](https://developers.openai.com/api/reference/resources/chat/subresources/completions/streaming-events) und der [Leitfaden zu Fehlercodes](https://developers.openai.com/api/docs/guides/error-codes).

## Lesart der Tabellen

- **typisiert**: ein typisiertes KPP-Feld.
- **Extras**: `Extras::fields` des genannten Elements, gebunden an `openai_chat`. Sie bleiben in diesem Dialekt; ein anderer Dialekt lehnt sie mit `Unsupported` ab ([Extras](cross-format.md#extras)). Verschachtelte Schlüssel verwenden Schlüsselpfade (`image_url.detail`).
- **Form**: eine Codec-eigene Markierung in `Extras::form`. Sie betrifft nur die Darstellung, und andere Dialekte ignorieren sie. `verbatim`-Markierungen bewahren die Schreibweisen `null` und `[]` deklarierter Schlüssel sowie nicht deklarierter Schlüssel mit dem Wert `null`.
- **Unsupported**: Das Dekodieren oder `check()` schlägt mit `ErrorKind::Unsupported { feature }` fehl; das Feature steht in Klammern.

**Zahlen.** Typisierte Zahlenfelder laufen über `u32`, `u64`, `i64` (`seed`) oder `f64`. Ein Wert außerhalb ihres Bereichs lässt das Dekodieren fehlschlagen, als `InvalidRequest` in einer Anfrage und als `ProviderError` in einer Antwort, statt verändert zu werden. Unbekannte Felder bleiben Byte für Byte erhalten, außer Schlüsseln mit Namen, die Kaeso nicht tragen kann ([unten](#schlüssel-die-kaeso-nicht-tragen-kann)).

## Anfrage: `CreateChatCompletionRequest`

| Wire-Feld | KPP | Anmerkungen |
|---|---|---|
| `model` | `GenerateRequest.model` typisiert | |
| `messages` | `system` + `messages` typisiert | Siehe [Nachrichten](#nachrichten-chatcompletionrequestmessage). |
| `temperature`, `top_p` | `sampling.temperature`, `sampling.top_p` typisiert | Als Ganzzahl geschrieben (`1`): Form `integers`, die Liste der so geschriebenen Schlüssel. Der Encoder schreibt einen solchen Schlüssel als Ganzzahl, solange sein Wert noch ganzzahlig ist, sodass `temperature: 1` als `1` zurückkommt, nicht als `1.0`; ein geänderter Wert wird als der neue Wert geschrieben. Aus anderen Dialekten: die `f64`-Schreibweise (`1.0`). |
| `max_completion_tokens` | `sampling.max_output_tokens` typisiert | Die Schreibweise, die für Anfragen aus jedem Quelldialekt geschrieben wird, außer das Profil des Anbieters verlangt `max_tokens` ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)). `CreateChatCompletionRequest` setzt dafür und für `max_tokens` kein Minimum, daher bleibt jede nicht negative Ganzzahl erhalten, auch `0`; eine negative ist `InvalidRequest`. |
| `max_tokens` (veraltet) | `sampling.max_output_tokens` typisiert | Form `max_tokens: "max_tokens"`. Beide mit demselben Wert vorhanden: Form `"both"`. Mit verschiedenen Werten gewinnt `max_completion_tokens`, und `max_tokens` wird zum Extra `max_tokens (differs from max_completion_tokens)`, das als `max_tokens` zurückgesendet wird; der Schlüssel benennt den Konflikt, wenn ein anderer Dialekt ihn ablehnt. |
| `stop` | `sampling.stop` typisiert | Schreibweise als String: Form `stop: "string"`; `[]`: Form `"array"`. Mehr als vier Sequenzen: `Unsupported` (`stop`). |
| `seed` | `sampling.seed` typisiert | Wird als `random_seed` gesendet, wenn das Profil des Anbieters es so festlegt ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)). |
| `frequency_penalty`, `presence_penalty` | `sampling.*` typisiert | Ganzzahlige Schreibweise wie bei `temperature` (Form `integers`). `0` wird für ein Ziel ohne Penalties weggelassen ([neutrale Werte](sampling.md#neutrale-werte)). |
| `n` | Form `n` bei `1` | `n > 1`: `Unsupported` (`n`, siehe [Sampling](sampling.md)), als Grenze von Kaeso: eine Auswahl pro Anfrage, für mehr sendet die App mehrere Anfragen; `0`: `InvalidRequest`. |
| `reasoning_effort` | `reasoning.effort` typisiert | Aus anderen Dialekten ([Aufwand und Budget](reasoning.md#aufwand-und-budget)): eine ausdrückliche Aufwandsstufe unverändert; Anthropic `thinking.disabled` wird zu `none`; ein Budget wird zu `low` (unter 4.096), `medium` (4.096 bis 16.383) oder `high` (16.384 und mehr). Werte `none` bis `max`; unbekannte Werte bleiben als `ReasoningEffort::Other` erhalten und gehen für Chat-Apps unverändert weiter, während `check()` für Anfragen aus anderen Dialekten Werte außerhalb des Enums der Spezifikation ablehnt (`reasoning.effort`). |
| `reasoning` `{effort, max_tokens, enabled, exclude}` (OpenRouter) | `reasoning` typisiert (`effort`, `budget_tokens`, `mode`, `exclude`) | OpenRouters einheitliches Reasoning-Objekt. `max_tokens` (positive Ganzzahl) setzt `mode = Enabled` und `budget_tokens`; `enabled: true` setzt `Adaptive` ohne erzwungenen Aufwand; `enabled: false` setzt `Disabled`; `exclude: true` verbirgt Reasoning in Antworten und Streams und behält `reasoning_tokens`. Widersprüchliche Kombinationen (`reasoning_effort` abweichend von `reasoning.effort`, `effort` mit `max_tokens`, `enabled: false` mit Aufwand oder Budget, `enabled: true` mit `effort: "none"`, `max_tokens: 0`) sind `InvalidRequest`. Unbekannte Schlüssel sind Extras `reasoning.<key>`, abgelehnt für Anbieter ohne `with_reasoning_object()` und über Dialekte hinweg. Anbieter mit `with_reasoning_object()` (OpenRouter, Vercel, Ollama Cloud) erhalten das `reasoning`-Objekt zurück; OpenAI und andere Chat-Anbieter erhalten `reasoning_effort` (oder ihren Thinking-Schalter). |
| `output_config` `{effort}` (von Anthropic) | `reasoning.effort` typisiert | Grok Build (früher Cursor) sendet es und die Anthropic-Formen weiter unten für Claude-Modelle. Wie `reasoning_effort`; ein anderer Wert daneben → `InvalidRequest`; andere Schlüssel → `Unsupported`. |
| `response_format` `{type: text}` | `output = Text` typisiert | Form `response_format_text`; unbekannte Schlüssel sind Extras `response_format.<key>`. |
| `response_format` `{type: json_object}` | `output = JsonObject` typisiert | Unbekannte Schlüssel sind Extras `response_format.<key>`. |
| `response_format` `{type: json_schema, json_schema: {name, description, schema, strict}}` | `output = JsonSchema` typisiert | Unbekannte Schlüssel sind Extras (`json_schema.<key>` für verschachtelte). Fehlendes `schema`: `{}` + Form `schema_absent`; fehlendes `json_schema`-Objekt: `InvalidRequest`. Ein Schema ohne Namen aus einem anderen Dialekt wird als `name: "response"` gesendet ([strukturierte Ausgabe](cross-format.md#strukturierte-ausgabe)). |
| `response_format` andere Typen | Extras `response_format` | Nur im selben Dialekt. |
| `tools[]` `{type: function, function: FunctionObject}` | `ToolDef::Function` typisiert (`name`, `description`, `parameters` roh, `strict`) | Unbekannte Schlüssel sind Extras (verschachtelt `function.<key>`). Namen außerhalb von `[a-zA-Z0-9_-]{1,64}` aus anderen Dialekten werden deterministisch umgeschrieben (`EgressCtx::tool_names`). |
| `tools[]` andere Typen (`custom`) | `ToolDef::Unknown` | Nur im selben Dialekt. |
| `tool_choice` `"auto"`, `"none"`, `"required"` | `ToolChoice::Auto`, `None`, `Required` typisiert | |
| `tool_choice` `{type: function, function: {name}}` | `ToolChoice::Tool(name)` typisiert | Mit unbekannten Schlüsseln: `ToolChoice::Unknown`. |
| `tool_choice` `{type: auto \| none \| any}`, `{type: tool, name}` (von Anthropic) | `ToolChoice::Auto`, `None`, `Required`, `Tool(name)` typisiert | Ein weiterer Schlüssel oder `name` beim falschen Typ → `InvalidRequest`. |
| `tool_choice` `allowed_tools`, `custom`, andere Strings | `ToolChoice::Unknown` | Nur im selben Dialekt. |
| `parallel_tool_calls` | `parallel_tool_calls` typisiert | |
| `safety_identifier` | `user` typisiert | KPP `user` ist die ID des Endbenutzers für die Missbrauchserkennung, und genau das ist `safety_identifier`. |
| `user` (veraltet) | `user` typisiert, wenn `safety_identifier` fehlt (Form `user`); sonst das Extra `user (sent alongside safety_identifier)`, das als `user` zurückgesendet wird | KPP `user` aus anderen Dialekten wird als `safety_identifier` gesendet. Ein Anbieter, dessen Profil kein Feld für den Endbenutzer hat, erhält keines von beiden ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)). |
| `stream` | `stream` typisiert | `false`: Form `stream_false`. |
| `modalities` | `output_modalities` typisiert | `[]`: Form `modalities_empty`. Andere Dialekte: `["text", "audio"]`, wenn sie Audio verlangen, weil der Text bei Chat dann das Transkript des Audios ist (`ResponseModalities`), sonst `["text"]`; ein Bild oder eine andere Modalität ist `Unsupported`. |
| `audio.voice`, `audio.format` | `audio_output.voice`, `.format` typisiert | Ein eigenes Stimmobjekt (`{"id": "voice_…"}`) und andere Schlüssel: Extras von `audio_output`. Andere Dialekte: Eine Stimme muss zu `VoiceIdsShared` und den eingebauten Stimmen der Beschreibung gehören (`alloy`, `ash`, `ballad`, `coral`, `echo`, `fable`, `nova`, `onyx`, `sage`, `shimmer`, `verse`, `marin`, `cedar`), und Audio braucht eine; ohne Format verlangt Kaeso `wav`, oder `pcm16`, wenn die Anfrage streamt, und der Antwort-Decoder nimmt den Medientyp daraus. |
| `stream_options.include_usage` | `StreamMode::On { include_usage }` typisiert | `stream_options` fehlt: Form `stream_options: "absent"`; ohne `include_usage`: Form `"no_include_usage"`; andere Schlüssel (`include_obfuscation`) sind Extras `stream_options.<key>`; bei ausgeschaltetem `stream`: das ganze Objekt als Form `stream_options_off`. Anfragen aus anderen Dialekten verlangen immer `include_usage: true`. Das Gateway braucht die Nutzung, setzt deshalb bei jeder Streaming-Anfrage `include_usage: true` und behält die ursprüngliche Anfrage der App in `EncodeCtx`; der Stream-Encoder der App blendet den Nutzungs-Chunk dann für Apps aus, die nicht danach gefragt haben. |
| `functions` und `function_call` (veraltet, oberste Ebene), `logit_bias`, `logprobs`, `metadata`, `moderation`, `prediction`, `prompt_cache_key`, `prompt_cache_options`, `prompt_cache_retention`, `service_tier`, `store`, `top_logprobs`, `verbosity`, `web_search_options` | Extras | Keine Entsprechung in KPP; über Dialektgrenzen abgelehnt ([Extras](cross-format.md#extras), [Sampling](sampling.md)), außer `prompt_cache_key`, das auf der [Extras-Allowlist](cross-format.md#extras) steht: OpenAI Responses bekommt es, andere Formate lassen es weg; und `prompt_cache_options` und `prompt_cache_retention`, die festlegen, wie lange Anthropic den Cache hält ([Cache-Hinweise](cross-format.md#cache-hinweise)); und die [neutralen Werte](sampling.md#neutrale-werte) `logprobs: false`, `top_logprobs: 0`, ein leeres `logit_bias` oder `metadata`, `store: false`, `service_tier: "auto"` und `verbosity: "medium"`, die weggelassen und in `kaeso-left-out` genannt werden. `null`-Werte sind Form. Gegenüber Anthropic etwa schlägt `functions` fehl mit `` `functions` comes from an OpenAI Chat Completions request and has no equivalent in Anthropic Messages. Remove it, or send the request to a model served through its original format. `` |
| unbekannte Schlüssel | Extras | Ein Schlüssel, der mit `header:` beginnt oder `.` enthält, wird abgelehnt ([Schlüssel, die Kaeso nicht tragen kann](#schlüssel-die-kaeso-nicht-tragen-kann)). |
| Header `openai-beta` | Extras `header:openai-beta` | Wird nur weitergeleitet, wenn die Anfrage an Chat geht; steht auf der [Extras-Allowlist](cross-format.md#extras), andere Dialekte verwerfen ihn also. |

### Nachrichten (`ChatCompletionRequestMessage`)

| Wire | KPP | Anmerkungen |
|---|---|---|
| führende `system`- und `developer`-Nachrichten | Blöcke in `GenerateRequest.system` | Der erste Block jeder Nachricht trägt die Form `message: {role, content}`, die Nachrichtengrenzen, die Rolle und die Schreibweise als String oder Array bewahrt; `name` und unbekannte Schlüssel der Nachricht sind Extras `message.<key>` an diesem Block. Eine führende Nachricht, deren erster Teil unbekannt ist, bleibt eine Nachricht mit `Role::System` und beendet die führende Folge. Aus anderen Dialekten: eine `system`-Nachricht. |
| spätere `system`- und `developer`-Nachrichten | `Message { role: System }` ([Systemnachrichten](cross-format.md#systemnachrichten)) | `developer`: Form `role: "developer"`. |
| `user` | `Message { role: User }` | `name` und unbekannte Schlüssel: Extras der Nachricht. |
| `assistant` | `Message { role: Assistant }`: Inhaltsteile, dann `refusal`, dann `tool_calls` | `content` fehlt: Form `content: "absent"`; `null`: verbatim; `[]`: kein Inhalt, wie bei `null` (Form `content: "array-empty"`); `name`, `function_call`: Extras; `audio: {id}`, eine frühere Audioantwort, die OpenAI aufbewahrt, wird zu einem `Block::Audio` mit `Source::FileId` nach dem Text, der nur bei OpenAI funktioniert ([Dateien](cross-format.md#dateien)). `annotations` steht nicht im Anfrageschema, aber die SDKs senden es mit jeder Antwort zurück: `[]` ist verbatim (Form), damit die Unterhaltung zu einem anderen Anbieter wechseln kann; ein nicht leerer Wert wird zu `TextBlock.citations` des ersten Textblocks, gebunden an Chat (ohne Text: Extras `annotations`), was andere Dialekte ablehnen (`citations`) und Chat als `annotations` zurücksendet. Aus anderen Dialekten gehen Textblöcke in `content`, die erste Verweigerung in `refusal` und Tool-Aufrufe in `tool_calls`, weil Chat sie nicht abwechselnd anordnen kann; Reasoning wird verworfen ([Reasoning](reasoning.md)); eine Runde, in der nichts bleibt, was Chat zeigen kann, etwa nur Reasoning, wird als `content: ""` gesendet, damit die Unterhaltung ihre Runden behält und die Regel von Chat erfüllt ist, dass eine Assistentennachricht ohne `tool_calls` Inhalt braucht. |
| `refusal` des Assistenten | `Block::Refusal` | |
| `function_call` des Assistenten (veraltet) | Extras `function_call` der Nachricht | `null` bleibt verbatim erhalten. Wird so zurückgeschrieben, wie es kam; andere Dialekte lehnen es ab (`messages[i].function_call`). |
| Assistent: `reasoning_content`, `reasoning` (Strings) und `reasoning_details` (OpenRouters Liste aus `reasoning.text`-, `reasoning.summary`- und `reasoning.encrypted`-Einträgen) | `Block::Reasoning` vor dem Inhalt, sobald eines der Felder da ist, mit dem Text des ersten lesbaren Felds oder ohne Text (`reasoning_details`: sein `text` als Text, sein `summary` als Zusammenfassung), und alle drei wie gesendet in der Form `replayed` | Apps schicken das Reasoning zurück, das ihnen ein Chat-Anbieter gestreamt hat (Qwen Code, opencode und die Grok Build TUI, früher Grok CLI). Chat-Anbieter erhalten die Felder wie gesendet zurück, außer mit `thinking_parts()` ([Chat-Anbieter](openai-chat-providers.md)); andere Dialekte verwerfen das lesbare Reasoning ([Reasoning](reasoning.md)). Eine Anfrage wird ihretwegen nie abgelehnt, gleich welchen Wert sie haben; `null` bleibt wörtlich erhalten. |
| `tool`-Nachrichten | `Block::ToolResult` in einer Nachricht mit `Role::User`; aufeinanderfolgende Tool-Nachrichten teilen sich eine KPP-Nachricht | `tool_call_id` wird zu `call_id`; Inhaltsteile werden zu verschachtelten Textblöcken; unbekannte Schlüssel sind Extras des Tool-Ergebnisses. `is_error` aus anderen Dialekten wird verworfen, weil Chat Fehler im Inhalt meldet ([Tool-Fehler](cross-format.md#tool-fehler)). Aus anderen Dialekten werden die Tool-Ergebnisse einer Benutzernachricht zu `tool`-Nachrichten, gefolgt von einer `user`-Nachricht mit den übrigen Blöcken. |
| `function`-Nachrichten (veraltet) | `Message { role: User }` mit einem `Block::Unknown`, der die ganze Nachricht enthält, dazu die Form `role: "function"` der Nachricht | Wird so zurückgeschrieben, wie sie kam; andere Dialekte lehnen sie ab (`` `function` message ``). |
| `content` als String oder Array | Form `content: "array"` (Nachricht oder Tool-Ergebnis); `[]`: Form `"array-empty"` | Ein String ist der Standard für einen einzelnen reinen Textblock. `[]` ist auf einer Assistentennachricht kein Inhalt und sonst ein leerer Textblock ([leerer Inhalt](cross-format.md#leerer-inhalt)). |
| eine Nachricht ohne `role` oder mit einer anderen Rolle | `InvalidRequest` (`param` `messages[i]`) | |

Das alte Function Calling hat keine IDs für Tool-Aufrufe, deshalb werden seine Runden keine KPP-Tool-Aufrufe und -Ergebnisse. Innerhalb dieses Dialekts bestehen sie stattdessen den Round Trip, mit den Parametern `functions` und `function_call` auf oberster Ebene als Extras. Die Fixture ist `fixtures/openai_chat/requests/legacy-functions.json`.

Andere Dialekte lehnen all das mit `Unsupported` ab und nennen die Teile so:

- die Parameter auf oberster Ebene als `functions` und `function_call`;
- das `function_call` eines Assistenten als `messages[i].function_call`;
- eine `function`-Nachricht als `` `function` message ``, mit dem Hinweis `Remove the message, or send the request to a model served through its original format.`

### Namen von Teilnehmern

Das `name` einer Nachricht unterscheidet Teilnehmer derselben Rolle. Multi-Agent-Frameworks setzen es: AutoGen bei Benutzernachrichten, CrewAI bei Tool-Nachrichten. Kein anderes Format hat das Feld, auch die Responses-API von OpenAI selbst nicht.

Kaeso lässt es daher für jedes andere Format weg und für einen Chat-Anbieter, dessen Profil `name` bei System-, Benutzer- und Assistentennachrichten ablehnt, etwa Groq. Der Header `kaeso-left-out` der Antwort nennt es nach der Nachricht, die die App gesendet hat, etwa `messages[1].name` (`openai_chat::names`).

Bei einem solchen Chat-Anbieter behalten Tool-Nachrichten ihr `name`, wie die aufgezeichnete Antwort von Mistral zeigt; andere Formate erhalten keines. Andere Chat-Anbieter erhalten jeden Namen wie gesendet. Ein als `null` gesendetes `name` ist Form: Es fällt überall weg, wo ein Name wegfällt, ohne Eintrag im Header. Fixtures: `requests/autogen-user-name.json`, `requests/crewai-tool-name.json`.

### Inhaltsteile

| Wire | KPP | Anmerkungen |
|---|---|---|
| `text` | `Block::Text` | Unbekannte Schlüssel: Extras des Blocks. |
| `prompt_cache_breakpoint` (Text-, Bild- und Dateiteile) | `cache: CacheHint { ttl: None }`, gebunden an Chat | Beide markieren das Ende eines wiederverwendbaren Präfixes; die TTL kommt aus `prompt_cache_options`. Nur Hinweise aus Chat werden zurückgesendet; Hinweise aus anderen Dialekten werden verworfen ([Cache-Hinweise](cross-format.md#cache-hinweise)). `mode` außer `explicit`: Form `mode`. |
| `cache_control` `{type: ephemeral, ttl?}` an einem Textteil (von OpenRouter, von Anthropic) | `TextBlock.cache` | Chat-Anbieter erhalten den Teil wie geschrieben; andere Werte → `Unsupported` für andere Formate. |
| `image_url.url` (`https:`) | `Block::Image { source: Url }` | |
| `image_url.url` (`data:<type>[;params];base64,<data>`, RFC 2397, Schema und `base64` in beliebiger Schreibung) | `Block::Image { source: Base64 }` | Ein anderer Kopf als `data:<type>;base64`, etwa mit Parametern (`;name=a.png`) oder in Großbuchstaben, bleibt in der Form `data_url` exakt erhalten, auch für `file.file_data`. Data-URLs, die nicht base64-kodiert sind oder keinen Medientyp haben, bleiben `Url`. |
| `image_url.detail` | Extras `image_url.detail` | Steht auf der [Extras-Allowlist](cross-format.md#extras): wird für andere Dialekte stillschweigend verworfen. |
| `file.file_data` (`data:`-URL) | `Block::Document { source: Base64 }` | Reines Base64 gilt als Medientyp `application/pdf`, der einzige Typ im Leitfaden von OpenAI zu Dateieingaben, mit Form `bare_file_data`, und wird wieder ohne Kopf geschrieben. |
| `file.file_id` | `Block::Document { source: FileId }`, gebunden an den Dateispeicher von OpenAI ([Dateien](cross-format.md#dateien)) | Zusammen mit `file_data`: Extras `file.file_id`. |
| `file.filename` | Extras `file.filename` | Der Dateiname, den OpenAI neben eingebettetem `file_data` verlangt, kein Titel, den das Modell sieht; daher wird er nie zu `DocumentBlock::title`. Steht auf der [Extras-Allowlist](cross-format.md#extras). Eingebettete Dokumente aus anderen Dialekten bekommen `document.<subtype>`, etwa `document.pdf`, weil jedes Beispiel in OpenAIs [Leitfaden zu Datei-Eingaben](https://developers.openai.com/api/docs/guides/file-inputs) einen mit `file_data` sendet. |
| `input_audio` `{data, format}` (Benutzer) | `Block::Audio { source: Base64 }` | `wav` ↔ `audio/wav` und `mp3` ↔ `audio/mpeg` (`ChatCompletionRequestMessageContentPartAudio`); `aiff`, `aac`, `ogg`, `flac` und `m4a`, die OpenRouter weiterreicht, ↔ `audio/aiff`, `audio/aac`, `audio/ogg`, `audio/flac`, `audio/m4a`. `prompt_cache_breakpoint` → `cache`. Ein anderes Format oder Mistrals bloßer base64-String → `Block::Unknown`. |
| `input_audio` `{data}` mit einer base64-Data-URL von Audio (Benutzer) | `Block::Audio { source: Base64 }` mit dem Medientyp der URL | So nehmen die ASR-Modelle von QwenCloud Audio in der Anfrage, ohne `format` ([Qwen-ASR](https://www.alibabacloud.com/help/en/model-studio/qwen-asr-api-reference), `providers/alibaba/requests/doc-asr-data-url`). Zurückgeschrieben wie empfangen: als Data-URL, mit `format` nur, wenn eines gesendet wurde. Ein Link in `data` → `Block::Unknown`. |
| `video_url.url` (Benutzer; OpenRouter und Moonshot, nicht OpenAI) | `Block::Video { source: Url / Base64 }` | Data-URLs wie bei `image_url`. |
| `refusal` (Assistent) | `Block::Refusal` + Form `part` | |
| andere Typen sowie `image_url`- und `file`-Teile außerhalb von Benutzernachrichten und `refusal`-Teile außerhalb von Assistentennachrichten | `Block::Unknown` | Nur im selben Dialekt. |

Für KPP aus anderen Dialekten lehnt `check()` ab:

- Textdokumente, Dokument-URLs sowie `title`, `context` und `citations` von Dokumenten;
- Bild-Datei-IDs sowie Bilder, Dokumente, Audio und Video in System- und Assistentennachrichten; solche in Tool-Ergebnissen wandern in die Benutzernachricht danach ([Medien in Tool-Ergebnissen](media.md#medien-in-tool-ergebnissen));
- Audio, das nicht base64 ist oder dessen Medientyp kein `input_audio.format` hat (`` audio media type `…` ``), und Video, außer das Profil nimmt `video_url`-Teile;
- Audio in Assistentennachrichten außer OpenAIs Audio-IDs, es sei denn, der Block hat ein Transkript, das als Text der Nachricht gesendet wird;
- eine Bild- oder andere Ausgabemodalität, Audio ohne Stimme, eine Stimme, die OpenAI nicht nennt, und Audioeinstellungen ohne Audioausgabe;
- Verweigerungen und Zitate außerhalb von Assistentennachrichten;
- über `check_foreign` die Zitate anderer Dialekte;
- unbekannte Reasoning-Modi und Aufwandsstufen außerhalb des Enums der Spezifikation.

Budgets und `disabled` werden umgerechnet ([Aufwand und Budget](reasoning.md#aufwand-und-budget)). Diese Hinweise werden stattdessen verworfen:

- Reasoning-Blöcke ([Reasoning](reasoning.md));
- Cache-Hinweise anderer Dialekte ([Cache-Hinweise](cross-format.md#cache-hinweise));
- `ToolResult::is_error`, dessen Information der Fehlerinhalt trägt ([Tool-Fehler](cross-format.md#tool-fehler));
- `reasoning.summary` und `reasoning.include_encrypted` anderer Dialekte, weil Chat kein Feld hat, das sie anfordert ([lesbares Reasoning und Zusammenfassungen](reasoning.md#lesbares-reasoning-und-zusammenfassungen));
- ein `web_search`-Tool und `web_search_call`-Items von OpenAI Responses, weil Chat keine gehostete Websuche hat ([weggelassene Tools](cross-format.md#weggelassene-tools));
- ein `text.verbosity` von OpenAI Responses, außer das Anbieterprofil nimmt `verbosity` an ([bedingte Einträge](cross-format.md#bedingte-einträge));
- `top_k`, das es in Chat nicht gibt, außer das Anbieterprofil nimmt es an (`with_top_k()`); in `kaeso-left-out` genannt ([Top K](sampling.md#top-k)).

`custom_tool_call`- und `local_shell_call`-Items von OpenAI Responses und ihre Ausgaben werden zu Tool-Aufrufen und `tool`-Nachrichten ([Tool-Verlauf von Codex](cross-format.md#tool-verlauf-von-codex)).

Ein Body, den der Codec nicht lesen kann, ist `InvalidRequest` und nennt das Feld und was es sein muss, mit gesetztem `param`, nie eine Parserposition: `` The request body is not a valid OpenAI Chat Completions request: `max_completion_tokens` must be an integer from 0 to 4294967295. ``

### Schlüssel, die Kaeso nicht tragen kann

Ein unbekannter Schlüssel, dessen Name mit `header:` beginnt oder `.` enthält, kann nicht getragen werden, weil KPP Header und Schlüsselpfade so schreibt. Er wird überall abgelehnt, wo der Codec ein Objekt Schlüssel für Schlüssel liest:

- im Body, in `stream_options`, in einem `response_format` vom Typ `text`, `json_object` oder `json_schema` und dessen `json_schema`;
- in Funktions-Tools und ihrem `function` sowie in einer benannten `tool_choice` und ihrem `function`;
- in `system`-, `developer`-, `user`-, `assistant`- und `tool`-Nachrichten;
- in `text`-, `refusal`-, `image_url`- und `file`-Teilen mit ihren Objekten `image_url`, `file` und `prompt_cache_breakpoint`;
- in Funktions-Tool-Aufrufen und ihrem `function`.

Die Anfrage ist dann `InvalidRequest`, etwa `` The request body is not a valid OpenAI Chat Completions request: the field `header:authorization` has a name Kaeso cannot carry; remove it. `` oder, bei einer Nachricht, `` The request contains an invalid OpenAI Chat Completions user message: the field `a.b` has a name Kaeso cannot carry; remove it. `` Ein Name über 64 Bytes wird gekürzt und endet auf `…`.

In ganz aufbewahrte Objekte, etwa unbekannte Teile, Tools und Tool-Auswahlen, Custom-Tool-Aufrufe, `function`-Nachrichten und andere `response_format`-Typen, wird nicht hineingesehen. In Antworten und Stream-Chunks ergibt dieselbe Regel einen `ProviderError` (in einem Stream ein `Error`-Event).

### Tool-Aufrufe (`ChatCompletionMessageToolCall`)

| Wire | KPP | Anmerkungen |
|---|---|---|
| `id`, `function.name` | `ToolCallBlock.id`, `.name` | Von Kaeso umgeschriebene Namen werden beim Dekodieren einer Antwort zurückübersetzt. Ein Aufruf in einer Antwort ohne `id` oder mit `""` bekommt `call_kaeso_<Antwort-ID>_<n>` (die Buchstaben und Ziffern der ID, `n` seine Position), damit Apps in anderen Formaten ihn beantworten können; Form `id` hält die empfangene Schreibweise (`null` für fehlend) für Chat-Apps fest. Streams machen es genauso, mit dem KPP-Blockindex als `n` und Form `tc`. |
| `function.arguments` | `ToolCallBlock.arguments` roh | Der JSON-Text im String, Byte für Byte. Text, der kein gültiges JSON ist oder umgebenden Leerraum hat, behält sein Literal in der Form `arguments`; KPP enthält dann `{}` für leeren Text und sonst den Text als JSON-String. Nach der Konvention von KPP bedeutet ein JSON-String in `ToolCallBlock.arguments`, dass der Anbieter Text gesendet hat, der kein JSON ist; für Aufrufe aus anderen Dialekten wird deshalb der Inhalt des Strings als `arguments` gesendet, Objekte, Arrays und andere JSON-Werte als ihr JSON-Text. |
| `index` in einer Anfrage, eine nichtnegative Ganzzahl | Form `index` | Die Nummer, die ein Stream-Delta dem Aufruf gibt (`ChatCompletionMessageToolCallChunk`) und die Grok Build (früher Cursor) und der Streaming-Helfer von openai-python in Anfragen wiederholen. Ein fertiger Verlauf ordnet Aufrufe und Ergebnisse über `id` zu, daher erhalten andere Formate sie nicht, und `kaeso-left-out` nennt sie nicht. Ein Chat-Anbieter erhält sie wie gesendet. `null` ist Form wie jedes `null`; jeder andere Wert und eine Zahl in einer Antwort ist ein Extra. Fixtures: `requests/cursor-tool-call-replay.json`, `requests/openai-python-stream-replay.json`. |
| unbekannte Schlüssel | Extras (verschachtelt `function.<key>`) | |
| `type: custom`, andere Typen | `Block::Unknown` | Wird in `tool_calls` zurückgesendet. Die Form `kept_calls` der Nachricht nennt die anderen Typen, die sie behalten hat; daran ist ein solcher Eintrag von einem ganz behaltenen Inhaltsteil zu unterscheiden. |
| `type` fehlt, mit einem `function`-Objekt | `Block::ToolCall`, Form `no_type` | `ChatCompletionMessageToolCall` verlangt `type`, manche OpenAI-kompatiblen Anbieter lassen es aber weg; nur Funktionsaufrufe haben ein `function`-Objekt, daher erreicht der Aufruf jede App. Wird ohne `type` zurückgeschrieben. |

## Antwort: `CreateChatCompletionResponse`

| Wire-Feld | KPP | Anmerkungen |
|---|---|---|
| `id`, `model` | `Response.id`, `.model` | Aus einem anderen Format die ID des Anbieters, unverändert ([IDs von Antworten](cross-format.md#ids-von-antworten)). |
| `object` | keins | Immer `chat.completion`; ein anderer Wert oder keiner: Form `object`. |
| `created`, `service_tier`, `system_fingerprint`, `metadata`, `moderation` | Extras | Eine Antwort ohne `created` in ihren Extras, etwa eine aus einem anderen Dialekt, bekommt `EncodeCtx::created_at` oder `0`. |
| `choices` | `choices[0]` | Mehr als eine Auswahl: `ProviderError`, da Kaeso jedes `n` über 1 in der Anfrage abgelehnt hat; keine: `ProviderError`; ein anderer `index` als 0: Extras `choice.index`. Ein 200-Body mit einem `error`-Objekt und ohne `choices`, den OpenRouter sendet, wenn der Anbieter nach dem 200 scheitert ([Errors and debugging](https://openrouter.ai/docs/api_reference/errors-and-debugging)), wird wie ein Stream-Fehler als dieser Fehler dekodiert. |
| `choices[0].logprobs` | Extras `choice.logprobs` | `null`: verbatim. |
| `choices[0].finish_reason` | `Response.stop` | `stop` ⇄ `EndTurn`, `length` ⇄ `MaxTokens`, `tool_calls` ⇄ `ToolUse`, `content_filter` ⇄ `ContentFilter`, andere Werte (etwa `function_call`) ⇄ `Other`. Aus anderen Dialekten: `StopSequence` und `PauseTurn` werden zu `stop`; `Refusal` wird zu `content_filter`, weil die Antwort zurückgehalten wurde. Eigene Werte anderer Dialekte werden zum nächstliegenden Chat-Wert: `max_tokens`, `max_output_tokens` und `model_context_window_exceeded` werden zu `length`, `tool_use` zu `tool_calls`, `refusal` zu `content_filter` und alles andere außerhalb des Enums der Spezifikation zu `stop`. Eine Antwort ohne Streaming und ohne `finish_reason`, das die Spezifikation verlangt: `ProviderError`. |
| `message.content` | `Block::Text` | Aus anderen Dialekten werden alle Textblöcke ohne Trennzeichen verbunden, weil Chat in Antworten keine Inhaltsteile hat. Ohne Trennzeichen deshalb, weil Anthropic eine Antwort rund um Zitate in mehrere Textblöcke teilt und die gestreamten Deltas, die ebenfalls kein Trennzeichen tragen, denselben `content` ergeben müssen. `content: ""` neben Tool-Aufrufen, wie DeepSeek einen Tool-Zug beantwortet, ist kein Textblock: Form `empty_content`, für Chat-Apps als `""` zurückgeschrieben. Andere Formate bekommen keine leere Nachricht, die OpenAI vor einem Aufruf nie sendet und auf die eine Responses-App mit eingeschaltetem `store` per ID zurückverweisen würde (`providers/deepseek/responses/recorded-thinking-tools-auto.json`). |
| `message.content` als Array von Teilen (Mistral, nicht in der OpenAI-Spezifikation) | `Block::Text` für jeden Teil, der genau `{type: "text", text}` ist; bei einem Profil mit `thinking_parts()` `Block::Reasoning` für einen `thinking`-Teil ([Chat-Anbieter](openai-chat-providers.md)); `Block::Unknown` für jeden anderen Teil. Ohne dieses Profil: Form `content_parts` | Ohne `thinking_parts()` als dasselbe Array zurückgeschrieben. Mit der Einstellung erhalten Chat-Apps einen String-`content` (`null` ohne Text) und `reasoning_content`, nie ein Array. Andere Dialekte erhalten den Text und das Reasoning; unbekannte Teile erreichen nur Chat-Apps, die sie als Array zurückerhalten ([Antworten](cross-format.md#antworten)). Quelle: Mistrals `AssistantMessage.content` (`ContentChunk[]`, https://docs.mistral.ai/openapi.yaml) und die Aufnahme `fixtures/openai_chat/providers/mistral/responses/recorded-reasoning-effort-high.json`; was Chat-Apps erhalten, steht in `fixtures/openai_chat/providers/mistral/for-chat-apps/`. |
| `message.reasoning_content`, `message.reasoning` und andere Schlüssel, die ein Profil in `reasoning_fields` nennt | zuerst `Block::Reasoning`, Form `reasoning_field` | Nur unter einem Profil, das den Schlüssel nennt ([Anbieterprofile](openai-chat-providers.md#anbieterprofile)); sonst Extras `choice.message.<key>`. Für Chat-Apps unter demselben Schlüssel zurückgeschrieben. |
| `message.annotations` | `TextBlock.citations` (roh, gebunden an Chat) | Ohne Inhalt: Extras `choice.message.annotations`. Zitate anderer Dialekte werden weggelassen ([Antworten](cross-format.md#antworten)). |
| `message.refusal` | `Block::Refusal` | |
| `message.tool_calls` | `Block::ToolCall` oder `Block::Unknown` | Wie in Anfragen. |
| `message.audio` | `Block::Audio` nach dem Text: base64-`data` mit dem Medientyp aus `audio.format` der Anfrage (`wav` `audio/wav`, `mp3` `audio/mpeg`, `flac`, `opus`, `aac`, `pcm16` `audio/l16; rate=24000; channels=1`), `transcript` typisiert, `id`, `expires_at` und andere Schlüssel als Extras des Blocks | Aus anderen Dialekten: der erste Audioblock, Geminis 16-Bit-PCM-Stücke zusammengefügt; `id` `audio_<Antwort-ID>`, `expires_at` das `created` der Antwort, weil nichts für eine spätere Runde aufbewahrt wird, und `transcript` `""`, wenn es keines gibt. |
| `message.function_call`, unbekannte Schlüssel | Extras `choice.message.<key>` | |
| Reasoning, unbekannte Blöcke anderer Dialekte | keins (oder `message.reasoning` für OpenRouter-Anfragen, `message.reasoning_content` mit `reasoning_effort`) | Werden in einer Chat-Antwort weggelassen ([Antworten](cross-format.md#antworten)), außer die Anfrage hat OpenRouters `reasoning`-Objekt ohne `exclude: true` gesendet: Dann geht lesbares Reasoning in `message.reasoning`. Mit einem `reasoning_effort` außer `none` geht es in `message.reasoning_content` ([lesbares Reasoning](reasoning.md#lesbares-reasoning-und-zusammenfassungen)). Mit `exclude: true` werden Reasoning-Felder aus Antworten jedes Dialekts weggelassen, während `usage.completion_tokens_details.reasoning_tokens` erhalten bleibt. Das Gateway bewahrt zurückspielbares Reasoning für die nächste Runde auf, zugeordnet den Tool-Aufrufen, vor denen es stand ([vom Gateway aufbewahrtes Reasoning](reasoning.md#vom-gateway-aufbewahrtes-reasoning), `kaeso_codecs::continuity`). |

Eine Antwort aus einem anderen Dialekt schreibt leere Werte so wie OpenAI: `content: null`, `refusal: null`, `annotations: []` und `logprobs: null`.

### Nutzung (`CompletionUsage`)

Die KPP-Felder folgen der Konvention unter [Nutzung](cross-format.md#nutzung).

| Wire | KPP |
|---|---|
| `prompt_tokens − cached_tokens − cache_write_tokens` | `input_tokens` |
| `prompt_tokens_details.cached_tokens` | `cache_read_tokens`, höchstens `prompt_tokens`; `cache_write_tokens` höchstens der Rest |
| `prompt_tokens_details.cache_write_tokens` | `cache_write_tokens` |
| `completion_tokens` | `output_tokens` (einschließlich Reasoning; ist `total_tokens` gleich `prompt_tokens + completion_tokens + reasoning_tokens`, wie SpaceX zählt, kommen die Reasoning-Token hinzu); `null` zählt, wie bei `prompt_tokens` und `total_tokens`, als fehlend (0) und bleibt in `raw` |
| `completion_tokens_details.reasoning_tokens` | `reasoning_tokens` |
| `total_tokens` | abgeleitet (`prompt_tokens + completion_tokens`); nicht eigens gespeichert, in `raw` erhalten |
| `prompt_tokens_details.audio_tokens`, `text_tokens`, `image_tokens`, `completion_tokens_details.audio_tokens`, `text_tokens`, `accepted_prediction_tokens`, `rejected_prediction_tokens` | nur `raw` (Aufschlüsselungen der typisierten Summen) |
| das ganze Objekt | `raw`, unverändert zurückgesendet, solange die typisierten Felder noch dazu passen; sonst gewinnen die typisierten Felder, und das rohe Objekt ergänzt die übrigen Schlüssel |

Aus anderen Dialekten: `prompt_tokens = input + cache_read + cache_write`, `prompt_tokens_details.cached_tokens = cache_read`, dazu `cache_write_tokens`, wenn es nicht null ist, und `completion_tokens_details.reasoning_tokens`, wenn KPP eine Reasoning-Zahl hat.

Mit einem Pricer in `EncodeCtx` schreibt der Encoder die Kosten der Anfrage als `cost`, `cost_partial`, `cost_currency`, `cost_in_currency` in `usage` und in das letzte Nutzungsereignis eines Streams ([Kosten in der Nutzung](cross-format.md#kosten-in-der-nutzung)).

## Streams: `CreateChatCompletionStreamResponse`

Einfache `data:`-Frames mit je einem JSON-Chunk, am Ende `data: [DONE]`.

| Wire | KPP-Event | Anmerkungen |
|---|---|---|
| erster Chunk | `ResponseStart { id, model }` | `created`, `service_tier`, `system_fingerprint`: Extras; `object` außer `chat.completion.chunk` oder keins: Form `object`. Hat der erste Chunk keinen Inhalt und ein leeres oder fehlendes `id` oder `model`, werden der Start und die Chunks ohne Inhalt danach zurückgehalten, bis beide Werte bekannt sind oder ein Chunk Inhalt trägt (ein Block- oder Antwort-Delta); dann geht der Start mit den bis dahin bekannten Werten hinaus, jeder aus dem ersten Chunk, der ihn nicht leer hatte. |
| `id`, `object`, `created`, `model`, `service_tier`, `system_fingerprint` in jedem Chunk | keins | Der Envelope wiederholt sich. Wo der Envelope eines Chunks von dem abweicht, den der Encoder aus `ResponseStart` neu aufbaut, bewahrt die Form `chunk.env` die Werte des Chunks und `chunk.env_absent` die Schlüssel, die ihm fehlen, sodass jeder Chunk, auch der erste, so zurückgeschrieben wird, wie er kam. Übereinstimmende Chunks folgen `ResponseStart`; ein Gateway, das dort `id` oder `model` umschreibt, schreibt sie also um. |
| `choices[0].delta.role` | Form `chunk.role` | Aus anderen Dialekten beginnt der Stream, sobald die Antwort startet, mit einem Rollen-Chunk, `delta: {"role": "assistant", "content": "", "refusal": null}`, dem ersten Chunk, den OpenAI selbst bei einer Textantwort sendet; so hört die App vom Stream, während das Modell nachdenkt ([Keepalives](cross-format.md#keepalives)). |
| `choices[0].delta.content` | einmal `BlockStart(Text)`, dann `BlockDelta(Text)` | Jedes Stück; ein `""`, solange kein Textblock offen ist, öffnet keinen, Form `chunk.et`, sodass andere Formate keinen leeren Text bekommen. Das gilt für den ersten Chunk von OpenAI, den zweiten Finish-Chunk von OpenRouter mit der Nutzung und den, mit dem DeepSeek einen Tool-Zug beendet (`providers/deepseek/streams/recorded-thinking-tools-stream.sse`, `fixtures/openai_chat/providers/openrouter/streams/recorded-free-stream.sse`). |
| `choices[0].delta.content` als Array von Teilen (Mistral) | `BlockDelta(Text)` für jeden Teil, der genau `{type: "text", text}` ist; mit `thinking_parts()` `BlockDelta(ReasoningText)` für jeden Text eines `thinking`-Teils, Form `rf`, mit den übrigen Schlüsseln des Teils (`closed`, `signature`) in der Form `thinking` an seinem letzten Delta, wie sie der Reasoning-Block einer Antwort behält. Jeder andere Teil (`reference`) und jeder Chunk eines `thinking`-Arrays, der kein Text ist, wird zu einem `BlockStart(Unknown)` mit der Form `part` (`content` oder `thinking`), gefolgt von seinem `BlockStop`, so wie eine Antwort sie als `Block::Unknown` behält; ein `thinking`-Teil mit übrigen Schlüsseln, aber ohne lesbaren Text, bleibt auf dieselbe Weise ganz erhalten. Ohne die Einstellung sind die anderen Teile Chunk-Extras `delta.content`, und die Form `cs` hält fest, wo jeder Teil stand | Ohne `thinking_parts()` erhalten Chat-Apps dasselbe Array zurück. Mit der Einstellung erhalten sie einen String-`content` und `reasoning_content`, und ein Chunk ohne Lesbares kommt ohne `content`; die behaltenen Teile bleiben, wie bei Antworten, nur in der protokollierten Antwort. Andere Dialekte erhalten den Text und das Reasoning und lassen den Rest weg. Mistral streamt so sein Denken, und das erste Token der Antwort kann im selben Array stehen (`fixtures/openai_chat/providers/mistral/streams/recorded-reasoning-effort-high-stream.sse`). Referenzen, für sich und in `thinking`, folgen dem OpenAPI-Dokument von Mistral (`ReferenceChunk`, `ThinkChunk`) in der konstruierten Datei `fixtures/openai_chat/providers/mistral/streams/reference-chunks.sse`. |
| `choices[0].delta.reasoning_content`, `delta.reasoning` und andere Schlüssel, die ein Profil in `reasoning_fields` nennt | einmal `BlockStart(Reasoning)`, dann `BlockDelta(ReasoningText)`; Form `chunk.rf` | Nur unter einem Profil, das den Schlüssel nennt; sonst Chunk-Extras `delta.<key>`. Der Reasoning-Block endet, wenn Text, eine Ablehnung oder ein Tool-Aufruf beginnt. Chat-Apps erhalten den Schlüssel im selben Chunk zurück. |
| `choices[0].delta.refusal` | einmal `BlockStart(Refusal)`, dann `BlockDelta(Refusal)` | |
| `choices[0].delta.tool_calls[]` mit neuem `index` | `BlockStart(ToolCall { id, name })` + `BlockDelta(ToolArguments)` für `arguments` | KPP-Blockindizes folgen der Reihenfolge, in der Blöcke beginnen; der Chat-`index` wird auf den KPP-Index abgebildet. Umgeschriebene Namen werden zurückübersetzt. Abweichungen in der Gestalt (fehlendes `id`, `type`, `function`, `name` oder `arguments`, ein unerwarteter `index`): Form `tc`. Unbekannte Schlüssel: Extras `tool_call.<key>` und `tool_call.function.<key>`. Ein anderer `type` als `function`: `BlockStart(Unknown)` und für seine späteren Einträge `BlockDelta(Unknown)`. Ein Eintrag ohne nicht leeres `id` oder `name`, die manche OpenAI-kompatiblen Anbieter in einem späteren Chunk senden: Der `BlockStart` und jedes Event danach werden zurückgehalten, bis beide angekommen sind, der Block endet oder der Stream endet oder abbricht; der Header trägt dann die späten Werte `id` und `name`, Namen zurückübersetzt. Die Form `tc` bewahrt ein `id` oder `name`, das der erste Eintrag als `""` hatte. |
| `choices[0].delta.tool_calls[]` mit bekanntem `index` | `BlockDelta(ToolArguments)` | Ein wiederholtes oder spätes `id`, `type` oder `name`: Form `tc`, der Name zurückübersetzt, sodass eine Chat-App in jedem Chunk den Namen bekommt, den sie definiert hat. Eine andere, nicht leere `id`, wo der Aufruf schon eine hat, ist ein neuer Aufruf mit demselben Index: Der frühere Block endet, und ein neues `BlockStart` beginnt, mit Form `tc.index`. |
| `choices[0].finish_reason` | `BlockStop` für jeden offenen Block, dann `ResponseDelta { stop }` | Abbildung wie bei Antworten. `""`, das kein Stoppgrund ist, zählt wie `null`: Form `chunk.cv`. Das `content: ""` eines Finish-Chunks öffnet keinen Textblock, wie unter `delta.content`. |
| `usage` (Chunk mit `choices: []`) | `ResponseDelta { usage }` | Nutzung wie unter [Nutzung](#nutzung-completionusage), roh erhalten. `choices` leer oder fehlend: Form `chunk.ch`. |
| `usage` auf einem Chunk vor `finish_reason` | zurückgehalten, Form `chunk.u` | Laufende Nutzung, die Anbieter auf Basis von vLLM mit `stream_options.continuous_usage_stats` in jedem Chunk senden, StepFun und Cloudflare auch ungefragt. KPP meldet Nutzung erst, nachdem der letzte Block endet. Der Decoder behält daher die jeweils neueste. Nutzung auf dem Finish-Chunk oder einem späteren Chunk ersetzt sie; sonst sendet der Decoder sie als eigenes `ResponseDelta { usage }` direkt vor `ResponseStop`, bei `[DONE]` oder wenn der Stream nach dem Finish-Chunk ohne `[DONE]` endet. Das `ResponseDelta` des Finish-Chunks trägt dann nur den Stoppgrund. Form `chunk.u` hält das Objekt jedes Chunks fest. Eine Chat-App, die Nutzung angefordert hat, bekommt diese Chunks mit `usage: null` zurück und die neueste Nutzung in einem eigenen letzten Chunk (siehe unten), oder jeden Chunk so, wie er kam, wenn sie `stream_options.continuous_usage_stats` angefordert hat; eine App, die sie nicht angefordert hat, bekommt keine Nutzung, und ein Chunk, der nur Nutzung enthielt, fällt für sie weg. Die Workers-AI-Modelle von Cloudflare zählen nur die eigenen Tokens jedes Chunks. Für die Modell-IDs, die `incremental_usage()` nennt (`@cf/`), addiert der Decoder die Zahlen. Jeder Chunk, Form `chunk.u` und die Chunks einer App eingeschlossen, trägt dann die Summe statt seiner eigenen Zahl. Nach dem Finish ist eine Zahl, die in jedem Token mindestens die Summe erreicht, die Gesamtzahl und tritt an die Stelle der Summe. Nur Token-Zahlen und `neurons` werden addiert; andere Werte sind die neuesten. Die Fixture ist `fixtures/openai_chat/streams/usage-every-chunk.sse`. |
| `usage: null`, `logprobs: null`, `finish_reason: null`, `content: null`, `refusal: null` | Form `chunk.kv`, `cv`, `dv` | |
| `choices[0].logprobs`, unbekannte Schlüssel der Auswahl | Extras `choice.<key>` am ersten Event des Chunks | |
| `delta.audio` | einmal `BlockStart(Audio)` (seine `id` in den Extras des Starts), dann `BlockDelta(Audio { data, transcript })` | `expires_at` und andere Schlüssel: Extras des Deltas. Aus anderen Dialekten: zuerst `{"id": "audio_<Antwort-ID>"}`, dann ein Chunk je Stück. |
| `delta.function_call`, unbekannte Schlüssel im Delta | Extras `delta.<key>` | Ein Chunk nach dem ersten ganz ohne typisierten Inhalt ist ein `Extra` (`{"event": null, "data": <chunk>}`). |
| `obfuscation` | Form `chunk.obf` | Wird nicht an Apps gesendet, wenn die Events aus einem anderen Dialekt kamen. |
| `moderation`, unbekannte Schlüssel im Chunk | Extras am ersten Event des Chunks | |
| `data: [DONE]` | `ResponseStop` (nach den `BlockStop`s noch offener Blöcke) | Ein Stream, der nach `finish_reason` ohne `[DONE]` endet: `ResponseStop` mit Form `no_done`; einer, der früher endet, mit oder ohne `[DONE]`: `Error`, weil die Antwort abgeschnitten wurde. Ein `[DONE]`-Frame mit SSE-Feldern ist ein `Extra`, und der Stream endet dann wie einer ohne `[DONE]`. |
| `data: {"error": {…}}` | `Error`, dekodiert wie ein Fehler-Body ohne Status | Der Decoder hört auf. Wird als derselbe Frame kodiert; kein `[DONE]` folgt. Auch dann, wenn der Chunk zusätzlich `choices` trägt, wie OpenRouter Fehler mitten im Stream sendet ([Errors and debugging](https://openrouter.ai/docs/api/reference/errors-and-debugging)); Fixture `fixtures/openai_chat/streams/error-in-chunk.sse`. |
| `choices[0].finish_reason: "error"` ohne `error`-Objekt | `Error` (`ProviderError`) | Keine fertige Antwort. Der Chunk bleibt in `KppError.raw` und geht so an Chat-Apps zurück, wie er kam. |
| `event: error`-Frames mit Daten, die manche OpenAI-kompatiblen Anbieter senden | `Error` | Dekodiert wie ein Fehler-Body ohne Status; als `data:`-Frame kodiert. Ohne Daten ist ein solcher Frame ein `Extra`. |
| ein `data:`-Frame, der kein JSON ist, ein Chunk, den Kaeso nicht lesen kann | `Error` (`ProviderError`) | Der Decoder hört auf. |
| SSE-Kommentare, Frames ohne Daten oder mit leeren Daten, andere benannte Events, Frames nach `[DONE]` | `Extra` (`{"comment"}` oder `{"event", "data", "text", "id", "retry", "other"}`, ohne `data` bei einem Frame, der keine hatte, und mit `text: true`, wenn die Daten kein JSON sind) | Nur im selben Dialekt; werden so zurückgeschrieben, wie sie kamen. |
| mehrere Auswahlen, eine Auswahl mit anderem `index` als 0 | `Error` mit `ProviderError` | |

Gruppierung in Chunks: Das erste Event jedes Chunks trägt die Form-Markierung `chunk`, die anderen tragen `in_chunk`, damit der Encoder sie wieder als einen Frame schreibt. Die Markierung enthält `n`, die Zahl der Events aus diesem Chunk, dazu die Gestalt-Markierungen oben.

Ein offener Chunk wird geschrieben, sobald ein Event ankommt, das nicht dazugehört: ein Event eines anderen Dialekts, `[DONE]` oder ein Fehler. So schiebt ein verworfenes Event nie einen Chunk hinter `[DONE]`. Nach `[DONE]` oder einem Fehler wird kein Chunk mehr geschrieben. Tool-Argumente für einen Block, den Chat nicht zeigen kann, werden weggelassen. Ein Tool-Aufruf aus einem anderen Dialekt, dessen Argumente leer geblieben sind, etwa ein Aufruf von Claude für ein Tool ohne Parameter, bekommt beim Ende seines Blocks einen weiteren Chunk mit `arguments: "{}"` ([Argumente von Tool-Aufrufen](cross-format.md#argumente-von-tool-aufrufen)).

Das SSE-Framing folgt der Spezifikation ([Server-sent Events](codec-design.md#server-sent-events)): Ein `id`, das NUL enthält, oder ein `retry`, das nicht aus ASCII-Ziffern besteht, die in ein `u64` passen, gilt als unbekanntes Feld. OpenAI sendet weder SSE-`id` noch `retry` noch unbekannte SSE-Felder. Ein Chunk, der sie hat, behält sie in der Form `chunk.sse` als `{"id", "retry", "other": [[name, value], …]}`. Der Chunk wird wie jeder andere dekodiert, und die Felder werden an Chat-Apps zurückgeschrieben.

Ein Frame ohne `data:`-Zeile, etwa `retry: 3000` oder `event: ping` allein, ist nach der Spezifikation kein Event. Er wird zu einem `Extra`, dessen rohes JSON keinen Schlüssel `data` hat, und wird ohne Datenzeile zurückgeschrieben. Benannte Events und Frames nach `[DONE]` bleiben vollständig erhalten und werden nur an Chat-Apps zurückgespielt.

OpenAI sendet `id`, `type` und `function.name` eines Tool-Aufrufs in dessen erstem Chunk, das Schema erlaubt sie aber auch in einem späteren. Manche OpenAI-kompatiblen Anbieter senden `id` und `name` dort, nach einem ersten Chunk mit `choices: []` und leerem `id` und `model`.

Anthropic und Responses kündigen beides beim Start eines Blocks an, deshalb hält der Decoder den Start und den Aufruf wie oben zurück, bis er sie kennt. Die Reihenfolge der Events ändert sich nie. Streams, die in diesem Format bleiben, werden Chunk für Chunk exakt zurückgespielt. Die Fixture ist `fixtures/openai_chat/streams/late-envelope-and-tool-header.sse`.

Events aus anderen Dialekten werden zu je einem Chunk, nach dem eröffnenden Rollen-Chunk, mit `logprobs: null` und `finish_reason`. Tool-Indizes werden in der Reihenfolge vergeben, in der Tool-Aufrufe beginnen. Zitate, opake Daten, unbekannte Blöcke und Extras anderer Dialekte werden weggelassen ([Antworten](cross-format.md#antworten)); Reasoning ebenso, außer die Anfrage hat OpenRouters `reasoning`-Objekt ohne `exclude: true` gesendet: Dann streamen Reasoning-Text und Zusammenfassungen als `delta.reasoning`, mit einem `reasoning_effort` außer `none` als `delta.reasoning_content`. Mit `exclude: true` bleiben Reasoning-Deltas für jeden Dialekt verborgen, während die Nutzung `reasoning_tokens` behält.

Während solche weggelassenen Inhalte ankommen, schreibt der Encoder getaktete SSE-Kommentare (`: keepalive`), die die SSE-Spezifikation und die Parser der SDKs ignorieren. Er schreibt einen, sobald sich 1.024 Bytes verborgenen Texts und Extra-Events eines anderen Dialekts, etwa Anthropic `ping`, angesammelt haben ([Keepalives](cross-format.md#keepalives)). `StreamEncoder::keepalive` gibt dem Gateway denselben Frame für Stille beim Anbieter.

Nutzung wird nur geschrieben, wenn die App danach gefragt hat (`EncodeCtx::stream` mit `include_usage`). Jeder Chunk hat dann `usage: null`, und ein letzter Chunk mit `choices: []` trägt die Nutzung. Aus anderen Dialekten ist das die zuletzt gemeldete Nutzung, mit den Eingabezahlen aus `ResponseStart`, wenn die spätere Meldung keine hat.

Die eigenen Streams eines Chat-Anbieters bekommen dieselbe Form, wo immer der Anbieter die Nutzung ablegt: DeepSeek und Mistral am abschließenden Chunk, Groq dort und in einem eigenen Chunk, Cloudflare an jedem Chunk. Ein Chunk mit einer Auswahl, der Nutzung trägt, geht mit `usage: null`, und Chunks ohne `usage`-Schlüssel behalten ihre Form. Die neueste Nutzung geht in einem eigenen Chunk mit `choices: []` vor `[DONE]`, oder der eigene `choices: []`-Nutzungschunk des Anbieters geht dort unverändert hin; einer, der vor dem Finish-Chunk kommt, wartet ebenfalls auf das Ende. So zählen Clients, die die Nutzung aller Chunks addieren, wie LangChain, sie einmal. Eine App, die die Nutzung an jedem Chunk mit vLLMs `stream_options.continuous_usage_stats` anfordert, bekommt diese Chunks unverändert, die von Cloudflare mit addierten Zahlen. `passthrough::for_stream`, das einen Stream desselben Dialekts weiterleitet, ohne ihn zu dekodieren, macht es genauso, und der Round Trip eines solchen Fixtures erwartet diese Form (`test_support::chat_usage_in_its_own_chunk`).

## Fehler (`ErrorResponse`)

Der Fehler-Body ist `{error: {message, type, param, code}}`.

| Signal | `ErrorKind` | Kodiert für KPP-Fehler von anderswo |
|---|---|---|
| `code: context_length_exceeded` | `ContextTooLong` | 400 `invalid_request_error`, Code `context_length_exceeded` |
| `type` oder `code` `insufficient_quota`, Abrechnungscodes | `Billing` | 429 `insufficient_quota`, Code `insufficient_quota` |
| `code` `server_is_overloaded` oder `service_unavailable_error` | `Overloaded` | siehe 503 |
| `code` `content_policy_violation`, `content_filter`, `bio_policy`, `cyber_policy`, `misalignment_policy_violation` oder `image_content_policy_violation` | `ContentFiltered` | 400 `invalid_request_error`, Code `content_policy_violation` |
| `code` `400003`, `400004` oder `451001` (Tencent TokenHub) | `ContextTooLong`, `NotFound` oder `ContentFiltered` | wie bei diesen Arten |
| 400, 409, 422 | `InvalidRequest` (und `Unsupported` beim Kodieren) | 400 `invalid_request_error` |
| 401 | `Authentication` | 401 `invalid_request_error` |
| 402 | `Billing` | 429 `insufficient_quota`, code `insufficient_quota` |
| 403 | `PermissionDenied` | 403 `request_forbidden` |
| 404 | `NotFound` | 404 `invalid_request_error` |
| 413 | `RequestTooLarge` | 413 `invalid_request_error` |
| 429 | `RateLimited` | 429 `rate_limit_error`, Code `rate_limit_exceeded`; mit `retry: after_reset`, ein bis zum Zurücksetzen aufgebrauchtes Kontingent, 429 `insufficient_quota`, Code `insufficient_quota` |
| 503 | `Overloaded` | 503 `service_unavailable_error`, Code `server_is_overloaded` |
| 408, 504, `code` `vector_store_timeout` | `Timeout` | 504 `server_error`, Code `timeout` |
| andere | `ProviderError` | sein 5xx-Status (außer 503) oder 500, `server_error` |
| `error.misalignment` (`MisalignmentErrorDetailsResource` im Schema `Error`), unbekannte Schlüssel in `error` | in `KppError.raw` erhalten (der ganze Body) | Wird nur erneut gesendet, wenn der Fehler aus Chat kam. |

Ein in der Tabelle genannter Code, in `code` oder `type`, hat Vorrang vor dem Status. Die Codes der Arten, die sich nach dem Status richten, sind `rate_limit_exceeded`, `rate_limit_error`, `slow_down`, `invalid_request_error`, `invalid_prompt`, die Bild-Codes und `server_error`. Sie entscheiden nur bei einem Fehler ohne HTTP-Status: einem Stream-Fehler oder einem Fehler im Body einer Antwort mit 200.

Bei einem solchen Fehler bestimmt ein numerischer `code` zwischen 400 und 599 die Art wie ein Status. OpenRouter sendet so den HTTP-Status, einen Status hat der Fehler aber trotzdem nicht.

Mit HTTP 402 melden OpenAI-kompatible Anbieter wie DeepSeek ein aufgebrauchtes Guthaben ([Fehlercodes von DeepSeek](https://api-docs.deepseek.com/quick_start/error_codes)), deshalb ist es `Billing`, was auch immer sein `code` sagt.

Die Codecs für Responses und Embeddings verwenden dieselbe Code-Tabelle (`openai_responses::error`), sodass ein Fehler in der OpenAI-Form in jeder OpenAI-API dieselbe Art, denselben `type` und denselben `code` hat. Die OpenAI-SDKs wählen ihre Exception-Klasse nach dem Status, `type` ist also nur eine zusätzliche Information.

`retry-after-ms` oder `retry-after` wird zu `retry_after`. Geschrieben wird es als `retry-after` in ganzen Sekunden, aufgerundet, dazu `retry-after-ms`, aufgerundet, wenn die Wartezeit einen Sekundenbruchteil hat. `param` wird zu `KppError.param`, wenn es ein String ist. Ein aus Chat dekodierter Fehler wird mit seinem ursprünglichen Status wieder kodiert, und mit seinem ursprünglichen Body, wenn dieser ein `error`-Objekt hat.

Ein Body, den Kaeso nicht als `ErrorResponse` lesen kann, bekommt seine Art allein vom HTTP-Status (Tabelle oben) und behält den rohen Body. Ohne Status, wie in einem Stream, ist seine Art `ProviderError`. Zu solchen Bodies gehören ein HTML-429 von einem Proxy, ein 503 als reiner Text, `{"error": "rate limited"}` und ein Body mit einem Schlüssel, den Kaeso nicht tragen kann.

Ein `error` als String wird zur Meldung. Drei weitere Formen werden ebenfalls gelesen: `{"object": "error", "message", "type", "param", "code"}` (Mistral, vLLM), auch ohne `object`, wenn `type` ein String ist (Cerebras), deren `message` als String die Meldung ist, deren `type` und `code` (eine Zahl ist ein Status) in die Art eingehen, deren `param` zu `KppError.param` wird und deren `raw_status_code` der Status ist, wenn ein Stream keinen hat; Validierungsfehler unter `detail`, eine Liste von `{loc, msg}` oben oder in `message` (Mistrals `HTTPValidationError`), die zu einer Meldung mit `<msg> (`<path>`)` je Eintrag werden, verbunden durch `; `, der Pfad so geschrieben wie in der Anfrage (ohne die Union-Glieder, die FastAPI nennt: `str`, `list[…]` und eine Rolle oder einen Chunk-Typ nach einem Index) und bei einem Eintrag in `param`; und ein `detail` als String, das `message` eines `detail`-Objekts oder ein alleinstehendes `message` als String (auch neben `error: null`), zitiert als `` The provider returned an error (HTTP 404): Not Found. ``. In einem Stream beendet ein Frame mit `object: "error"` den Stream mit diesem Fehler. Sonst lautet die Meldung `` The provider returned an error (HTTP 503) that is not in the OpenAI error format: <body> ``. Der Body wird nach 500 Bytes gekürzt, und in einem Stream fehlt der Meldung der HTTP-Teil. Ein lesbarer Body ohne Meldung bekommt `The provider returned an error without a message.`

Der Codec liest aus dem Text keine Bedeutung. Ein Anbieter, dessen Antwort auf einen falschen Schlüssel keinen Authentifizierungsstatus hat, nennt diese Meldung in `refused_key_messages` in `crates/kaeso-core/src/provider.rs`. Das Gateway meldet einen solchen Fehler dann als `Authentication` (bei SpaceX `Incorrect API key provided` mit HTTP 400). Ebenso nennt ein Anbieter, dessen Fehler zum Kontextfenster keinen eigenen Code hat, einen Teil seiner Meldung in `context_window_messages`, und das Gateway meldet ihn als `ContextTooLong` (bei Mistral `too large for model with`).

## Modelle

`GET /v1/models` und `GET /v1/models/{model}` sind in `crates/kaeso-codecs/src/openai_models.rs` umgesetzt, das die Codecs für Chat, Responses und Embeddings gemeinsam nutzen, weil alle OpenAI-APIs Modelle in derselben Gestalt auflisten. Die Fixtures liegen in `fixtures/openai_chat/models/`, und alle drei Codecs prüfen an ihnen den Round Trip. Quellen: die Schemas `Model` und `ListModelsResponse` der Spezifikation und die Operationen `listModels` und `retrieveModel`, deren `x-oaiMeta`-Beispiele als Fixtures dienen. Die Anfrage einer App ist OpenAI, wenn sie keinen Header trägt, der ein anderes Format nennt (`dispatch::models_dialect`, siehe [Modelllisten](codec-design.md#modelllisten)); das Gateway kodiert dann mit `openai_chat`.

### Query-Parameter

`listModels` dokumentiert keine. Jeder Parameter wird prozentdekodiert als Extra `query.<name>` des dekodierenden Dialekts aufbewahrt: als String oder, wenn er sich wiederholt, als Array. Fehlerhafte Escapes sind `InvalidRequest`.

OpenAI blättert nicht, deshalb ruft das Gateway `ModelList::page` ohne Standardlimit auf, und eine OpenAI-App bekommt immer die ganze Liste. Das Pfadsegment `{model}` kommt prozentkodiert an, da IDs feinabgestimmter Modelle `:` enthalten, und der Router des Gateways dekodiert es.

### `Model` ⇄ `kaeso_kpp::ModelInfo`

| Wire-Feld | KPP | Kodiert, wenn KPP keinen Wert hat |
|---|---|---|
| `id` | `id` | (erforderlich) |
| `object` (`"model"`, optional) | Form `object`, nur wenn es abweicht | `"model"` |
| `created` (Unix-Sekunden) | `created_at` | `0` |
| `owned_by` | `owned_by` | `"kaeso"`: Der Eigentümer ist unbekannt, wie bei einem von Anthropic gelisteten Modell, und das Modell wird vom Kaeso-Gateway bereitgestellt. |
| `shutdown_date` (`YYYY-MM-DD` oder `null`) | `retires_at` (dieses Datum um 00:00 UTC) | `null` |
| `name` (nur geschrieben) | `display_name` | weggelassen |
| `context_length`, `top_provider` `{context_length, max_completion_tokens}` (nur geschrieben) | `context_window`, `max_output_tokens` | weggelassen |
| `architecture` `{modality, input_modalities, output_modalities}` (nur geschrieben) | `input_modalities`, `output_modalities`; `modality` verbindet sie als `text+image->text`, wenn beide bekannt und nicht leer sind | weggelassen |
| `pricing` `{prompt, completion, input_cache_read, input_cache_write, internal_reasoning}`, USD pro Token als Dezimal-Strings (nur geschrieben) | `prices` `input`, `output`, `cache_read`, `cache_write`, `reasoning`, USD pro Million Token, exakt durch eine Million geteilt (`"3.00"` wird `"0.000003"`) | weggelassen |
| `supported_parameters` (nur geschrieben) | `features`: `Tools` ist `tools` und `tool_choice`, `Reasoning` ist `reasoning`, `ReasoningEffort` ist `reasoning_effort`, `StructuredOutput` ist `response_format` und `structured_outputs`, `Temperature` ist `temperature` | weggelassen; `[]`, wenn `features` leer ist |
| unbekannte Schlüssel | Extras-Felder | |

Das Gateway listet Modelle aus seinem Katalog: Es setzt `owned_by` auf die ID des Anbieters und `created_at` auf das Veröffentlichungsdatum des Modells, wenn der Katalog eines hat. Auch die nur geschriebenen Felder füllt es aus dem Katalog ([Modelle auflisten](../../api/model-api.md#modelle-auflisten)). Es sind die Felder der Liste von OpenRouter (Fixture `providers/openrouter/models/list-recorded.json`), aus denen Apps, die OpenAI-Modelllisten lesen, Name, Grenzen, Modalitäten und Preise eines Modells nehmen. Der Codec liest sie nicht: Eine Liste, die sie sendet, wie die von OpenRouter, behält sie als Extras und bekommt sie so zurück, wie sie kamen; die Anbietererkennung des Gateways liest `context_length` von dort.

Ein Feld, das fehlend ankommt oder als `null`, wo der Standard ein Wert ist, wird in der Form `none` vermerkt und genauso geschrieben; `shutdown_date` ist in der Spezifikation optional. `object` ist in der Spezifikation Pflicht, aber OpenRouters Liste ([`GET /api/v1/models`](https://openrouter.ai/docs/guides/overview/models)) lässt es in der Liste und bei jedem Modell weg, daher wird es genauso gelesen (Fixture `providers/openrouter/models/list-recorded.json`). Ein `shutdown_date`, das kein `full-date` ist, ergibt `ProviderError`. Extras aus jedem der drei OpenAI-Dialekte werden von allen drei Encodern berücksichtigt.

### `ListModelsResponse` ⇄ `ModelList`

| Wire-Feld | KPP |
|---|---|
| `object` (`"list"`, optional) | Form `object`, nur wenn es abweicht; fehlend oder `null` in der Form `none` |
| `data` | `models` |
| unbekannte Schlüssel | Extras-Felder |
| ein bloßes Array von Modellen statt des Objekts, wie Together AI es sendet | `models`, Form `bare_list` |
| `models` mit einem `slug` je Modell statt `data`, wie `GET /v1/models` es dem Zugriffstoken eines ChatGPT-Abos sendet ([Models and inference](https://developers.openai.com/siwc/token-sharing-open-source/models-and-inference)) | `models`, jeder `slug` als `id`, die übrigen Felder als Extras-Felder; Form `plan_list` |

Für OpenAI-Apps geht dabei etwas verloren: `lifecycle`, `deprecated_at`, `has_more` und Extras anderer Dialekte (Anthropic `capabilities`, `line`) haben kein Feld und werden weggelassen ([Antworten](cross-format.md#antworten)). Ein `retires_at`, das nicht auf Mitternacht UTC fällt, wird auf sein UTC-Datum gekürzt, und eines nach dem Jahr 9999 wird als `shutdown_date: null` geschrieben. `created` ist eine Ganzzahl und wird so geschrieben, wie es gespeichert ist; ein Wert in Millisekunden bleibt also einer.

`encode_model_request` baut `GET /v1/models/{model}` ohne Header und Body (`retrieveModel` der Spezifikation); den Schlüssel fügt das Gateway hinzu. `encode_models_request` baut `GET /v1/models` (`listModels` der Spezifikation, das keine Query-Parameter kennt; eine Query mit `limit`, `after_id`, `before_id`, `lifecycle` oder anderen Parametern ist daher `Unsupported`). In `decode_models` und `decode_model` geht ein Status außerhalb von 2xx an `decode_error`. Die ID `.` oder `..` ist `InvalidRequest`, weil URL-Parser ein solches Segment auch prozentkodiert entfernen.
