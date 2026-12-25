---
title: OpenAI Realtime
description: Wie Kaeso die Ereignisse der Realtime-API von OpenAI über WebSocket liest und was es aus jedem entnimmt.
order: 8
---

Schlagen Sie nach, wie Kaeso die Ereignisse der Realtime-API von OpenAI liest, wie Apps sie senden und wie OpenAI sie beantwortet. Prüfen Sie die Seite, bevor Sie den Echtzeit-Codec oder den Sitzungs-Proxy des Gateways ändern.

- **Codec:** `kaeso_codecs::openai_realtime` (`crates/kaeso-codecs/src/openai_realtime/`)
- **Fixtures:** `crates/kaeso-codecs/fixtures/openai_realtime/`, aus der Referenz und den Typen des SDK gebaut, nicht live aufgezeichnet

**Quellen.** Die Referenz der Realtime-API von OpenAI, [Client-Ereignisse](https://platform.openai.com/docs/api-reference/realtime-client-events) und [Server-Ereignisse](https://platform.openai.com/docs/api-reference/realtime-server-events), gelesen am 2026-12-02, und das offizielle Python-SDK `openai` 3.57.0 (`types/realtime/`, `resources/realtime/realtime.py`).

## Entscheidungen

- **Zwischen den Sockets steht kein KPP-Typ.** Ein Echtzeit-Socket erreicht nur OpenAI, deshalb werden Ereignisse nicht übersetzt: Das Modul liest sie ohne I/O, und das Gateway gibt sie weiter, wie sie geschrieben sind. Es ist kein `Codec` und fügt keine `DialectId` hinzu; Fehler vor dem Öffnen des Sockets nutzen das Fehlerformat von OpenAI.
- **Vier Ereignisse sind typisiert.** `session.update`, `response.create`, `response.done` und `error` tragen, worauf das Gateway reagiert. Drei weitere werden für das Anfrageprotokoll gemessen. Jedes andere Ereignis wird als JSON-Objekt mit einem nicht leeren String `type` geprüft und danach benannt.
- **Jedes Ereignis hat eine Größengrenze.** `MAX_EVENT_BYTES` beträgt 16 MiB: OpenAI nimmt bis zu 15 MiB Audio in einem `input_audio_buffer.append`, und die Grenze lässt Platz für das Ereignis darum.
- **Nur die aktuelle Schnittstelle.** Die Beta-Schnittstelle (`OpenAI-Beta: realtime=v1`) benennt Ereignisse und Sitzungsfelder anders, deshalb lehnt `Unserved::Beta` sie ab, statt zu raten.

## Ereignisse, die eine App sendet

| Ereignis | Gelesen als | Was Kaeso entnimmt |
| --- | --- | --- |
| `session.update` | `ClientEvent::SessionUpdate` | `session.type`, `session.model`, `session.instructions`, `session.audio.input.format`, `session.audio.output.format`; `with_model` schreibt den Namen des Anbieters für ein Modell, das das Ereignis nennt, und `encode` schreibt das Ereignis mit jedem anderen Feld, wie es war |
| `response.create` | `ClientEvent::ResponseCreate` | `response.instructions`, `response.max_output_tokens`, wenn es eine Zahl ist, `response.output_modalities` und was `response.input` hinzufügt |
| `input_audio_buffer.append` | `ClientEvent::AudioAppend` | Die Bytes von `audio` nach dem Dekodieren, für die Audiosekunden im Protokoll |
| `conversation.item.create` | `ClientEvent::ItemCreate` | `text` und `transcript` der Inhaltsteile eines Nachrichten-Items mit ihrer `role`, für ein Protokoll, das Inhalte behält; `added` liest seinen Text, sein Audio und seine Bilder, um eine Antwort zu zählen, die OpenAI nicht zählt |
| jedes andere | `ClientEvent::Other` | Sein `type` |

## Ereignisse, die OpenAI sendet

| Ereignis | Gelesen als | Was Kaeso entnimmt |
| --- | --- | --- |
| `session.created`, `session.updated` | `ServerEvent::Session` | Typ, Modell, Anweisungen, Tools und Transkriptionsmodell der Sitzung und ihre Audioformate, mit denen die Audiolängen gemessen werden |
| `response.done` | `ServerEvent::ResponseDone` | `response.id`, `response.status`, `response.usage` sowie Text und Transkripte von `response.output` |
| `error` | `ServerEvent::Error` | `error.type`, `code`, `message`, `param` und `event_id` |
| `response.created` | `ServerEvent::ResponseCreated` | `response.id` |
| `response.output_audio.delta` | `ServerEvent::AudioDelta` | Die Bytes von `delta` nach dem Dekodieren; `response_id` liest seine Antwort |
| `response.output_text.delta`, `response.output_audio_transcript.delta`, `response.function_call_arguments.delta`, `response.mcp_call_arguments.delta` | `ServerEvent::TextDelta` | `response_id` und `delta` |
| `input_audio_buffer.speech_started`, `speech_stopped`, `committed` | `ServerEvent::SpeechStarted`, `SpeechStopped`, `InputCommitted` | `audio_start_ms` und `audio_end_ms` |
| `conversation.item.input_audio_transcription.completed` | `ServerEvent::InputTranscript` | `transcript`, als das, was der Nutzer gesagt hat; `transcribed` liest `usage`: die Tokens des Transkriptionsmodells oder die Sekunden Audio |
| jedes andere | `ServerEvent::Other` | Sein `type` |

## Nutzung

`response.usage` (`RealtimeResponseUsage` im SDK) zählt gecachte Tokens innerhalb von `input_tokens` und innerhalb von Text, Audio und Bild. `Usage` in KPP zählt sie getrennt, deshalb zieht der Codec sie ab.

| Wire-Feld | `Usage` in KPP |
| --- | --- |
| `input_tokens` abzüglich `input_token_details.cached_tokens` | `input_tokens` |
| `input_token_details.cached_tokens` | `cache_read_tokens` |
| `input_token_details.audio_tokens` abzüglich `cached_tokens_details.audio_tokens` | `input_audio_tokens` |
| `input_token_details.image_tokens` abzüglich `cached_tokens_details.image_tokens` | `input_image_tokens` |
| `cached_tokens_details.image_tokens` | `cache_read_image_tokens` |
| `cached_tokens_details.audio_tokens` | `cache_read_audio_tokens` |
| `output_tokens` | `output_tokens` |
| `output_token_details.audio_tokens` | `output_audio_tokens` |

Text-Tokens sind, was von jeder Zahl übrig bleibt. Gecachte Audio-Tokens kosten den Preis `cache_read_audio` von KPMR oder den Preis für Cache-Lesen, wo ein Modell keinen hat. Kostet Audio in der Eingabe des Modells anders als Text, gelten die Kosten dann als unbekannt.

Eine Antwort ohne `response.done` wird aus ihren Deltas gezählt: 20 Tokens für eine Sekunde Audio des Modells, 10 für eine Sekunde der App, wie es der [Kostenleitfaden](https://developers.openai.com/api/docs/guides/realtime-costs) von OpenAI nennt, und etwa 4 Zeichen pro Text-Token.

## Audioformate

`AudioFormat` liest `RealtimeAudioFormats` aus dem SDK: `audio/pcm` ist 16-Bit-PCM mit einem Kanal bei `rate`, 24000, wenn es fehlt, und `audio/pcmu` und `audio/pcma` sind G.711 mit 8000 Bytes pro Sekunde. `milliseconds` macht aus den dekodierten Bytes eines Ereignisses eine Länge, aufgerundet.

## Öffnen und Schließen

| Funktion | Was sie tut |
| --- | --- |
| `read_subprotocols` | Liest `Sec-WebSocket-Protocol`: den Schlüssel hinter `openai-insecure-api-key.`, ob `realtime` angeboten wird und ob `openai-beta.` nach der Beta-Schnittstelle fragt |
| `is_client_secret` | Unterscheidet ein kurzlebiges Client-Secret, `ek_…`, von einem Schlüssel |
| `Unserved::from_path`, `error` | Benennt den Teil der API, zu dem ein Pfad unter `/v1/realtime/` gehört (WebRTC, Client-Secrets, SIP, Übersetzungen), und gibt den Fehler `Unsupported` dafür, für reine Transkriptionssitzungen und für die Beta-Schnittstelle |
| `event_id` | Liest die `event_id`, die eine App ihrem Ereignis gab |
| `cancel_event` | Schreibt das `response.cancel` für eine Antwort |
| `error_event` | Schreibt ein `error`-Ereignis in der Form von `RealtimeErrorEvent` aus dem SDK, dessen `error.event_id` das Ereignis der App nennt, auf das es antwortet, und den Close-Code für eine Sitzung, die damit endet: 1008 bei dem, was die App beheben kann, sonst 1011 |

## Azure OpenAI

Der Echtzeit-Endpunkt von Azure OpenAI sendet und nimmt dieselben Ereignisse, deshalb kann dieses Modul sie unverändert lesen. Nur das Öffnen unterscheidet sich: Die Adresse ist `/openai/v1/realtime?model=…` oder `/openai/realtime?api-version=…&deployment=…` für eine datierte API-Version, und der Schlüssel steht in `api-key` (`lib/azure.py` im SDK, `_configure_realtime`). Kaeso öffnet den Socket von Azure noch nicht.
