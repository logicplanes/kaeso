---
title: Formatübersetzung
description: Erfahren, was erhalten bleibt, wenn eine App das Modell eines anderen Anbieters aufruft, und was Kaeso ablehnt.
order: 3
---

Ihre App kann jedes Chat-Modell in ihrem eigenen Format aufrufen: Das OpenAI SDK kann Claude aufrufen und das Anthropic SDK ein OpenAI-Modell. Diese Seite zeigt Ihnen, was dabei erhalten bleibt, was Kaeso ablehnt und wie sich Reasoning-Einstellungen zwischen den Anbietern übertragen.

```mermaid
flowchart TD
  accTitle: Formatübersetzung
  accDescr: Eine App mit dem OpenAI-SDK sendet Chat Completions. Im Gateway decodiert der Chat-Completions-Codec von KPP die Anfrage in die kanonische Anfrage von KPP, und der Messages-Codec codiert sie für Anthropic. Die Antwort nimmt denselben Weg zurück.
  app[Ihre App mit dem OpenAI-SDK]:::outside
  subgraph kpp [KPP, im Gateway]
    decode[Chat-Completions-Codec]
    canonical[Kanonische Anfrage]:::accent
    encode[Messages-Codec]
  end
  provider[Anthropic]:::outside
  app -- Chat Completions --> decode
  decode -- decodieren --> canonical
  canonical -- codieren --> encode
  encode -- Messages --> provider
```

KPP, das Kaeso Provider Protocol, hat einen Codec für jedes API-Format: OpenAI Chat Completions, Responses und Embeddings, Anthropic Messages sowie Gemini mit seinen Embeddings. Die Antwort nimmt denselben Weg zurück, bei einem Stream Event für Event. Embeddings gehen nur an Embeddings-Modelle, die nur manche [Anbieter](supported-providers.md) haben. Entscheidungen in den Entscheidungsformaten von OpenAI, TypeSafe und Gemini wechseln nur untereinander und gehen nur an Entscheidungsmodelle ([Decisions-API](../api/decisions.md)). Die [Modell-API](../api/model-api.md) listet die Endpunkte jedes Formats.

## Drei Regeln

1. **Gleiches Format, kein Verlust.** Eine Anfrage, die den Anbieter im selben Format erreicht, in dem sie kam, kommt so an, wie sie gesendet wurde. Nur der Modellname wird zur Modell-ID des Anbieters. Ein Stream fordert immer die Nutzung an, doch die App sieht sie nur, wenn sie danach gefragt hat. Es gibt fünf Ausnahmen. Bei einem Tool, dessen Schema der Anbieter in keiner Form annimmt, wird eine Union an der Wurzel seiner Parameter zu einem Objekt, das der Header `kaeso-adapted` der Antwort nennt, und eine Wurzel ohne `type` bekommt `type: "object"` ([Tool-Schemas mit Union-Wurzel](../development/kpp/cross-format.md#tool-schemas-mit-union-wurzel)). Eine Aufwandsstufe für ein Modell ohne Aufwandsstufen und adaptives Denken für ein Modell ohne Reasoning werden weggelassen ([Modelle ohne Aufwandsstufen](../development/kpp/reasoning.md#modelle-ohne-aufwandsstufen)). Claude Opus 4.7 und neuer nehmen nur ihr Standard-Sampling an, daher lässt Kaeso `temperature`, `top_p` und `top_k` weg, und ein Denk-Budget wird zu adaptivem Denken. Ein Anbieter im Anthropic-Format, der `top_k` ignoriert, etwa DeepSeek oder MiniMax, bekommt es nicht ([Top K](../development/kpp/sampling.md#top-k)). Ein JSON-Schema mit Objekt als Wurzel geht als JSON-Modus samt Schema im System-Prompt an ein Modell ohne strukturierte Ausgabe, dessen Anbieter einen JSON-Modus hat ([strukturierte Ausgabe](../development/kpp/cross-format.md#strukturierte-ausgabe)).
2. **Ablehnen, nie weglassen.** Wechselt eine Anfrage das Format, lehnt Kaeso ein Feld, das das Ziel nicht umsetzen kann, mit einem Fehler ab, der es nennt. Weg lässt es nur Hinweise, die nicht ändern, was das Modell schreibt, die wenigen optionalen Tools, die dem Ziel fehlen, Reasoning-Einstellungen, die das Modell nicht annimmt, und Einstellungen mit dem Wert, den die API ohnehin verwendet. Diese nennt der Header `kaeso-left-out` der Antwort ([weggelassene Tools](../development/kpp/cross-format.md#weggelassene-tools), [neutrale Werte](../development/kpp/sampling.md#neutrale-werte)).
3. **Signiertes Reasoning geht nur nach Hause.** Verschlüsseltes oder signiertes Reasoning sendet Kaeso nur an das Format und den Anbieter zurück, die es ausgegeben haben.

## Was erhalten bleibt

- **Unterhaltungen.** Systemanweisungen, Züge von Benutzer und Assistent, Text, Bilder und Dokumente sowie Audio und Video, wo das Ziel sie nimmt ([Audio und Video](../development/kpp/media.md#audio-und-video)). Eine Systemnachricht mitten in einer Anthropic-Unterhaltung erreicht OpenAI als spätere Systemnachricht, und eine mitten in einer OpenAI-Unterhaltung erreicht Anthropic als Text des nächsten Benutzerzugs.
- **Tools.** Funktions-Tools, Tool-Auswahl, parallele Tool-Aufrufe, Tool-Aufrufe und Tool-Ergebnisse. Bilder und Dateien, die ein Tool zurückgegeben hat, erreichen ein Chat-Completions-Modell in der Benutzernachricht nach den Ergebnissen, weil seine Tool-Nachrichten nur Text enthalten ([Medien in Tool-Ergebnissen](../development/kpp/media.md#medien-in-tool-ergebnissen)).
- **Tool-Namen und Aufruf-IDs.** Nimmt das Ziel einen Namen oder eine ID nicht an, schreibt Kaeso sie auf feste Weise um und übersetzt sie in der Antwort zurück. Andere Zeichen werden zu `_`, der Name wird passend gekürzt, und ein Hash des Originals wird angehängt. OpenAI nimmt bis zu 64 Buchstaben, Ziffern, `_` und `-` an, Anthropic bis zu 128.
- **Strukturierte Ausgabe.** JSON-Schemas und der JSON-Modus, den Modelle ohne ihn, etwa Claude, als Satz im System-Prompt bekommen. Ein Modell ohne strukturierte Ausgabe, etwa das von DeepSeek, bekommt ein Schema als JSON-Modus seines Anbieters samt Schema im System-Prompt, wo der Anbieter einen hat: Die Antwort ist JSON, das Schema aber nur angewiesen, nicht erzwungen ([strukturierte Ausgabe](../development/kpp/cross-format.md#strukturierte-ausgabe)).
- **Sampling.** Temperatur, Top P, maximale Token und Stoppsequenzen, wo das Ziel sie hat. Ein Wert behält seine Bedeutung, wird aber so geschrieben, wie das Ziel ihn schreibt. `1` kann also als `1.0` ankommen. Bei einem Modell, das über OpenAI Responses bedient wird, etwa Grok, beendet Kaeso die Antwort selbst an einer Stoppsequenz oder an einem Limit unter 16 Token ([OpenAI Responses im Gateway](../development/kpp/sampling.md#openai-responses-im-gateway)).
- **Die ID des Endnutzers.** `metadata.user_id` bei Anthropic und `safety_identifier` bei OpenAI. OpenAI nimmt höchstens 128 Zeichen an und bittet um einen Hash der Nutzer-ID, daher erreicht eine längere Anthropic-ID, etwa die von Claude Code, OpenAI als ihr SHA-256-Hash; der Header `kaeso-adapted` der Antwort nennt das.
- **Reasoning.** Aufwandsstufen und Denk-Budgets werden ineinander umgerechnet ([Reasoning](#reasoning)).
- **Streams.** Kaeso übersetzt sie Event für Event in das Format der App.
- **Audioantworten.** Zwischen Chat Completions und Gemini: OpenAIs Audiomodelle antworten Gemini-Apps und Geminis Sprachmodelle Chat-Apps, wenn Stimme und Format auf beiden Seiten existieren ([Audio- und Bildantworten](../development/kpp/media.md#audio--und-bildantworten)).

## Was Kaeso ablehnt

Wechselt eine Anfrage das Format, lehnt Kaeso Folgendes mit einem Fehler ab, der das Feld nennt. Jede Liste gilt für jeden Anbieter, den Kaeso in diesem Format aufruft, und manche Anbieter lehnen weitere Felder ab ([Worin sich Anbieter unterscheiden](providers.md#worin-sich-anbieter-unterscheiden)).

### Anfragen an Anthropic

- `seed`, Frequency- und Presence-Penalties außer 0 und eine Temperatur über 1
- ein JSON-Schema ohne Schlüssel
- Verweigerungen im Verlauf
- Bilder außer JPEG, PNG, GIF und WebP und Dokumente außer PDF und reinem Text
- Audio, und Video außer für MiniMax
- Audio- und Bildausgabe
- die Aufwandsstufe `minimal`

### Anfragen an OpenAI Chat Completions

- mehr als vier Stoppsequenzen
- Textdokumente, Dokument-URLs, Dokumenttitel, Kontext und Zitate
- Bild-Datei-IDs sowie Bilder, Dokumente und Audio außerhalb von Benutzernachrichten
- Audio außer base64-WAV und -MP3, und Video, außer für Anbieter, die mehr dokumentieren
- Bildausgabe und eine Stimme, die OpenAI nicht nennt

### Anfragen an OpenAI Responses

- Penalties außer 0
- Textdokumente, Dokumenttitel, Kontext und Zitate
- Audio und Video sowie Audio- und Bildausgabe

### Anfragen an jeden Anbieter

Diese lehnt Kaeso in jedem Format ab, auch wenn das Format gleich bleibt:

- mehr als eine Auswahl (`n`)
- gespeicherter Zustand: `conversation` und `background`, sowie `store: true` und `previous_response_id` außer bei einem Anbieter, der Antworten aufbewahrt, in einem Projekt, das es erlaubt ([Gespeicherte Antworten](../console/organizations-and-projects.md#gespeicherte-antworten))

### Anfragen über Formate hinweg

- Felder des App-Formats, für die KPP keinen Platz hat, etwa `logprobs`, `logit_bias` und `service_tier` von Chat Completions, außer sie haben den Wert, den die API ohne sie verwendet
- das veraltete Function Calling von Chat Completions: `functions`, `function_call` und `function`-Nachrichten
- eingebaute Tools eines anderen Formats, etwa die Websuche, und ihre Ergebnisse
- Zitate und Datei-IDs eines anderen Anbieters

### Token-Zählung

`/v1/messages/count_tokens`, `/v1/responses/input_tokens` und `:countTokens` von Gemini fragen den Anbieter des Modells nach der Zahl. Hat der Anbieter keinen Endpunkt zum Zählen von Token, prüft Kaeso die Anfrage so, wie das Modell sie nehmen würde, und antwortet im Format der App mit einer eigenen Schätzung, ohne etwas zu senden. Die Antwort trägt `kaeso-adapted: count_estimated`, denn eine Schätzung trifft nie genau die Zahl des Anbieters. Wie die Schätzung Text, Tools, Bilder und Dokumente zählt, steht unter [Token-Zählung](providers.md). Audio und Video, deren Länge Kaeso nicht liest, lassen sich nicht schätzen: Eine solche Anfrage bekommt 400.

## Prompt-Caching

Kaeso hält das Prompt-Caching am Laufen, wenn eine Anfrage das Format wechselt:

- Claude cacht nur, worum eine Anfrage bittet, und Apps in den Formaten von OpenAI, etwa Codex, bitten nie darum. Kaeso bittet für sie: nach den Tools, nach dem System-Prompt und am Ende der Unterhaltung. Jeder Zug liest die früheren Züge dann zum Cache-Preis aus Claudes Cache, statt sie noch einmal voll zu bezahlen. Eine App, die ihre eigenen Cache-Punkte setzt, behält genau diese.
- Bittet die App OpenAI, ihren Cache länger als fünf Minuten zu halten, mit `prompt_cache_retention` oder `prompt_cache_options`, hält Claude ihn eine Stunde.
- Der `prompt_cache_key` einer App geht mit, wenn eine Chat-Completions-Anfrage an ein Responses-Modell geht oder umgekehrt, sodass der Anbieter die Sitzung weiter zum selben Cache schickt.
- Ein [ChatGPT-Konto](../console/provider-keys.md#mit-einem-chatgpt-konto-anmelden) findet zwischengespeicherte Eingaben über eine Sitzung, nicht über `prompt_cache_key`. Kaeso sendet ihm für jede Unterhaltung eine, abgeleitet aus der Sitzung von Codex, sonst aus dem `prompt_cache_key` der App, sonst aus der Sitzung, die die App nennt, etwa Claude Code.

## Was Kaeso weglässt

Hat das Ziel keinen Platz für sie, lässt Kaeso Hinweise weg, die nicht ändern, was das Modell schreibt:

- Cache-Hinweise und Prompt-Cache-Keys
- Beta- und Versions-Header
- Bilddetail und Dateinamen
- `thinking.display` von Anthropic und Kontextverwaltung von Anthropic, die nur früheres Denken entfernt
- das Fehler-Flag eines Tool-Ergebnisses, das OpenAI nicht kennt; der Text des Ergebnisses sagt weiterhin, was fehlschlug
- `seed` für ein Modell, das über OpenAI Responses bedient wird, weil es dort kein Feld dafür gibt
- Einstellungen mit dem Wert, den die API ohne sie verwendet, etwa `frequency_penalty: 0`, `logprobs: false` oder `store: false`, die Chat-Apps wie NextChat mit jeder Anfrage senden; der Header `kaeso-left-out` der Antwort nennt sie ([neutrale Werte](../development/kpp/sampling.md#neutrale-werte))
- das `name` einer Chat-Completions-Nachricht, das Teilnehmer derselben Rolle unterscheidet und das kein anderes Format hat; der Header `kaeso-left-out` der Antwort nennt es ([Namen von Teilnehmern](../development/kpp/openai-chat.md#namen-von-teilnehmern))

Anfragen, die in Responses übersetzt werden, tragen `store: false`, sodass OpenAI nichts speichert.

## Reasoning

So rechnet Kaeso Reasoning-Einstellungen um:

| Von der App | Nach | Wird zu |
| --- | --- | --- |
| Ein Denk-Budget | OpenAI | Eine Aufwandsstufe: unter 4.096 Token `low`, 4.096 bis 16.383 `medium`, ab 16.384 `high` |
| Ein Denk-Budget | Claude Opus 4.7 und neuer | Adaptives Denken mit der Aufwandsstufe, für die das Budget steht, wie bei OpenAI |
| Ausgeschaltetes Denken | OpenAI | Die Aufwandsstufe `none` |
| Eine Aufwandsstufe von `low` bis `max` | Claude mit adaptivem Denken | Adaptives Denken mit dieser Aufwandsstufe |
| Eine Aufwandsstufe von `low` bis `max` | Claude ohne adaptives Denken | Ein Budget: `low` 2.048, `medium` 8.192, `high`, `xhigh` und `max` 24.576 Token |
| Die Aufwandsstufe `none` | Claude | Keine Einstellung zum Denken; das Modell denkt nur, wenn es das standardmäßig tut |

- **Aufwandsstufe und Budget.** Eine Aufwandsstufe hat Vorrang vor einem Budget in derselben Anfrage. Ein Claude-Modell hat kein adaptives Denken, wenn sein Katalogeintrag das sagt. Claude 4.5 und früher haben keines.
- **Ein Budget anpassen.** Kaeso passt ein Budget an die Regeln von Anthropic an: mindestens 1.024 Token und weniger als `max_tokens`. Ist `max_tokens` 1.024 oder kleiner, beträgt das Budget 1.024, und Kaeso erhöht `max_tokens` um 1.024, damit die Antwort ihren Platz behält.
- **Denken und Sampling.** Schaltet Kaeso das Denken von Claude für eine Anfrage aus einem anderen Format ein, lässt es `temperature`, `top_p` und `top_k` weg. Anthropic lehnt sie zusammen mit Denken ab. Die eigenen Einstellungen einer Anthropic-App gehen so hinaus, wie sie kamen, außer an Claude Opus 4.7 und neuer, die keine davon annehmen: Kaeso lässt sie für jede App weg und nennt sie in `kaeso-left-out`.
- **Erzwungene Tool-Aufrufe.** Anthropic lehnt Denken mit Budget zusammen mit einem erzwungenen Tool-Aufruf ab (`required` oder ein benanntes Tool). Kaeso sendet die Anfrage dann ohne Denken. Adaptives Denken behält das erzwungene Tool. DeepSeek lehnt jedes Denken zusammen mit einem erzwungenen Tool-Aufruf ab, daher schaltet Kaeso das Denken von DeepSeek für eine solche Anfrage ab und nennt es in `kaeso-adapted`, außer die Anfrage setzt das eigene `thinking`-Feld von DeepSeek.
- **Tool-Züge von anderswo.** Bei eingeschaltetem Denken mit Budget enthalten die Tool-Aufrufe des letzten Assistenten-Zugs vielleicht kein Denken, das Claude wiedergeben kann, etwa weil ein anderer Anbieter sie erzeugt hat. Kaeso sendet die Anfrage dann ohne Denken. Adaptives Denken bleibt eingeschaltet.
- **Wann Reasoning eingeschaltet wird.** Der Katalog sagt, ob ein Modell Reasoning nutzt (`capabilities.reasoning` in KPMR). Bei einem solchen Modell schaltet `reasoning: {summary: "auto"}` oder OpenRouters `reasoning: {enabled: true}` ohne Aufwandsstufe das Denken von Claude in seiner Standardtiefe ein: adaptives Denken oder das Budget von 8.192 Token. Eine Anthropic-App, die Denken ohne Aufwandsstufe einschaltet, erhält das verschlüsselte Reasoning von OpenAI für den nächsten Zug zurück. Kaeso schaltet Reasoning nie für ein Modell ein, das kein Reasoning nutzt oder von dem das nicht bekannt ist. Eine Aufwandsstufe oder adaptives Denken für ein solches Modell lässt Kaeso weg; `enabled`-Denken oder ein Budget lehnt es ab.
- **OpenRouters `reasoning`-Objekt.** Chat-Completions- und Responses-Apps können OpenRouters `reasoning`-Objekt (`effort`, `max_tokens`, `enabled`, `exclude`) an jedes Modell senden. `effort`, `max_tokens` und `enabled` werden wie die nativen Einstellungen oben zwischen Formaten übersetzt; widersprüchliche Kombinationen wie `effort` mit `max_tokens` oder `enabled: false` mit einem Budget erhalten 400. `exclude: true` verbirgt Reasoning aus der Antwort, behält aber `reasoning_tokens` in der Nutzung.

## Reasoning zwischen Zügen

Reasoning von einem anderen Anbieter kommt im eigenen Format der App zurück, mit dem Original darin verpackt, damit die App es zurücksenden kann. Eine Responses-App erhält ein Reasoning-Item, das es in `encrypted_content` enthält. Eine Anthropic-App erhält einen `thinking`-Block, der es in `signature` enthält.

Sendet die App es zurück, stellt KPP das Original für den Anbieter wieder her, der es geschrieben hat. Übersetzte Anfragen mit einer anderen Aufwandsstufe als `none` fordern von OpenAI sein verschlüsseltes Reasoning an, damit auch dieses zurückkommen kann.

### Chat Completions

Chat Completions hat kein Feld für Reasoning. Bedient Claude oder ein OpenAI-Modell über Responses eine Chat-Completions-App, behält das Gateway das Reasoning vor jedem Tool-Aufruf. Es fügt dieses Reasoning wieder ein, wenn die App das Tool-Ergebnis sendet, sodass das Modell seinen Gedankengang durch Tool-Schleifen behält.

- Das Gateway hält es für `KAESO_CONTINUITY_REASONING_TTL` in Valkey, standardmäßig 1 Stunde, und `0s` schaltet es ab. Es ist mit dem Hauptschlüssel verschlüsselt, geht nur an Anfragen mit dem API-Schlüssel zurück, der die Anfrage gestellt hat, und wird nie protokolliert.
- Reasoning nach dem letzten Tool-Aufruf behält es nicht, ebenso wenig Reasoning aus einem fehlgeschlagenen Stream.
- Ist das Reasoning weg, weil es abgelaufen ist, ein anderer Schlüssel den Zug sendet oder Valkey nicht erreichbar ist, läuft die Anfrage ohne es weiter.

Die Metrik `kaeso_reasoning_continuity_total` zählt behaltenes, wiederhergestelltes, fehlendes und nicht verfügbares Reasoning ([Zustand und Metriken](../self-hosting/monitoring.md)).

### Gemini-Apps

Eine Gemini-App erhält kein Reasoning von einem anderen Anbieter, weil ein Thought-Part es nicht tragen kann: `google-genai` liest `thoughtSignature` als Base64. Bedient Claude oder ein OpenAI-Modell über Responses eine Gemini-App, behält das Gateway das Reasoning vor jedem Tool-Aufruf anhand der ID des Aufrufs und fügt es wieder ein, wie bei Chat Completions. Bedient ein Gemini-Modell eine Gemini-App, erreichen seine Thought Signatures die App und kommen so zurück, wie Gemini sie geschrieben hat.

### Responses-Apps, die `store` anlassen

Eine Responses-App, die `store` anlässt, wie das Vercel AI SDK standardmäßig, sendet das Reasoning und die Nachrichten der Antwort als `item_reference`-Items auf ihre IDs zurück. Kaeso bewahrt keine Antworten auf, deshalb bewahrt das Gateway für eine solche App auf, worauf eine Tool-Schleife zurückzeigt. Das ist das Reasoning vor jedem Tool-Aufruf, wie für Chat Completions, und der Text, den das Modell direkt vor dem Aufruf schrieb, etwa „Ich sehe mir das Wetter in Paris an.“ Beides setzt es dort ein, wo die Verweise hinzeigen. Ein Verweis auf Reasoning in einem Zug ohne Tool-Aufrufe, wo kein Modell es zurück braucht, wird weggelassen und in `kaeso-left-out` genannt.

Beides bewahrt das Gateway mit dem Hauptschlüssel verschlüsselt auf und gibt es nur an Anfragen mit demselben API-Schlüssel zurück, für `continuity.reasoning_ttl`, standardmäßig eine Stunde ([Kontinuität des Reasonings](../self-hosting/configuration.md#kontinuität-des-reasonings)). Den Text bewahrt es nur auf, wo das Projekt beim Anbieter gespeicherte Antworten erlaubt; `0s` schaltet beides ab, auch für Chat-Completions- und Gemini-Apps. Mit einer Guardrail, die maskierte Werte in der Antwort wiederherstellt, enthält der aufbewahrte Text diese Werte. Anderen Text bewahrt Kaeso nicht auf: Einen Verweis auf eine Nachricht außerhalb eines Tool-Zugs, etwa eine frühere Antwort in einem Chat, lehnt es mit `400` ab. Ebenso einen Verweis, dessen Reasoning oder Text weg ist, weil er abgelaufen ist, ein anderer Schlüssel den Zug sendet oder die App vorher `store: false` gesendet hat. Die Ablehnung verlangt die Items selbst, wie SDKs sie mit `store: false` senden. Verweise auf anderes bleiben abgelehnt ([gespeicherte Antworten](../console/organizations-and-projects.md#gespeicherte-antworten)).

### Lesbares Reasoning

Was eine App vom Reasoning sieht, folgt dem, was sie in ihrem eigenen Format anfordert:

- Eine Responses-App, die `reasoning.summary` setzt, erhält das Denken von Claude als Reasoning-Zusammenfassungen, gestreamt als `response.reasoning_summary_text.delta`-Events. Das Gateway fordert von Claude zusammengefasstes Denken an, das Claude Opus 4.7 und später sonst verbergen.
- Eine Anthropic-App mit eingeschaltetem Denken erhält die Reasoning-Zusammenfassungen eines OpenAI-Modells als Denk-Text. Das Gateway fordert sie bei OpenAI an, es sei denn, die App hat `thinking.display` auf `omitted` gesetzt. OpenAI kann Zusammenfassungen für Organisationen verweigern, die es nicht verifiziert hat, und Kaeso gibt seinen Fehler weiter.
- Eine Chat-Completions-App mit OpenRouters `reasoning`-Objekt ohne `exclude: true` erhält lesbares Reasoning in `message.reasoning` und `delta.reasoning`. Das Gateway fordert von Claude zusammengefasstes Denken, von OpenAI Responses `summary: "auto"` und von Gemini Thoughts an. Mit `exclude: true` bleibt Reasoning aus der Antwort weg. Andere Chat-Completions-Apps sehen kein Reasoning, eine Gemini-App keines von einem anderen Anbieter.
