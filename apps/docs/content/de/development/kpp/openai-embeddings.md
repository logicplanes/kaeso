---
title: OpenAI Embeddings
description: Wie jedes Feld des Formats OpenAI Embeddings auf KPP abgebildet wird und zurück.
order: 8
---

Schlagen Sie hier jedes Feld des Formats OpenAI Embeddings nach: wohin es in KPP gehört und woher seine Abbildung stammt. Prüfen Sie es, bevor Sie ändern, wie der Codec das Feld liest oder schreibt.

- **Codec:** `kaeso_codecs::openai_embeddings::OpenAiEmbeddings` (`crates/kaeso-codecs/src/openai_embeddings/`)
- **Endpunkte:** `POST /v1/embeddings` und die [Modell-Endpunkte](#modelle), die alle OpenAI-Codecs teilen
- **Fixtures:** `crates/kaeso-codecs/fixtures/openai_embeddings/`

**Quellen.** Die OpenAPI-Spezifikation von OpenAI im Commit `e95c0fe615f45a19e8878af923a729948445a6bd` (`CreateEmbeddingRequest`, `CreateEmbeddingResponse`, `Embedding`, `ErrorResponse`), die [Referenz zum Erstellen](https://developers.openai.com/api/reference/resources/embeddings/methods/create) und der [Leitfaden zu Fehlercodes](https://developers.openai.com/api/docs/guides/error-codes).

## Lesart der Tabellen

- **typisiert**: ein typisiertes KPP-Feld.
- **Extras**: `Extras::fields`, gebunden an `openai_embeddings`; ein anderer Dialekt lehnt sie ab ([Extras](cross-format.md#extras)).
- **Form**: eine Codec-eigene Markierung in `Extras::form`; `verbatim` bewahrt die Schreibweise `null` deklarierter Schlüssel.

## Anfrage: `CreateEmbeddingRequest`

| Wire-Feld | KPP | Anmerkungen |
|---|---|---|
| `model` | `EmbedRequest.model` typisiert | Erforderlich. |
| `input` String | `input = [EmbedInput::Text]` typisiert | Die kanonische Schreibweise für einen Text. |
| `input` Array von Strings | `EmbedInput::Text` je String typisiert | Array mit einem Element: Form `input: "array"`. |
| `input` Array von Token-IDs | `input = [EmbedInput::Tokens]` typisiert | Die kanonische Schreibweise für ein Token-Array. |
| `input` Array von Token-ID-Arrays | `EmbedInput::Tokens` je Array typisiert | Array mit einem Element: Form `input: "nested"`. |
| `input` leeres Array | `input = []` | Für die API ungültig (`minItems: 1`); `EmbedRequest::validate()`, das das Gateway nach dem Dekodieren ausführt, lehnt es mit `InvalidRequest` ab. |
| `input` jede andere Gestalt (Zahlen, die kein `u32` sind, gemischte Arrays) | `InvalidRequest` | |
| `encoding_format` `float`, `base64` oder fehlend | `encoding` `Float`, `Base64` oder `Float` typisiert | Ausdrückliches `float`: Form `encoding_format: "float"`. Andere Werte: `InvalidRequest`, weil KPP keinen Platz für sie hat. |
| `dimensions` | `dimensions` typisiert | |
| `user` | `user` typisiert | |
| `null`-Werte | Form (`verbatim`) | |
| unbekannte Schlüssel | Extras | Ein Schlüssel, der mit `header:` beginnt oder einen `.` enthält, lässt sich nicht mitführen: `InvalidRequest` (`` the field `…` has a name Kaeso cannot carry; remove it ``). |
| Header `openai-beta` | Extras `header:openai-beta` | Wird nur an Embeddings weitergeleitet. |

Die Spezifikation erlaubt 1 bis 2.048 Eingaben und höchstens 8.192 Token je Eingabe. Der Codec setzt diese Grenzen nicht durch, und der Anbieter antwortet mit seinem eigenen 400, wenn sie überschritten werden.

`decode_request` lehnt Anfragen zum Generieren und zum Zählen von Token ab (`generation request`). `check()` lehnt sie ebenfalls ab, außerdem Anfragen, die Text- und Token-Eingaben mischen (`mixed text and token inputs`), und alles, was `cross::check_foreign` ablehnt, etwa Extras anderer Dialekte ([Anfragen](cross-format.md#anfragen)).

## Antwort: `CreateEmbeddingResponse`

| Wire-Feld | KPP | Anmerkungen |
|---|---|---|
| `object` (`list`) | keins | Ein anderer Wert: Form `object`. |
| `model` | `EmbedResponse.model` typisiert | |
| `data[].index` | `Embedding.index` typisiert | |
| `data[].embedding` Array von Zahlen | `EmbeddingVector::Float` (`f64`, identisch zurückgeschrieben) typisiert | |
| `data[].embedding` String | `EmbeddingVector::Base64` (wie empfangen) typisiert | Hat der Anbieter in der anderen Kodierung geantwortet, werden Antworten in das `encoding_format` der App umgewandelt, das aus `EncodeCtx::request` kommt: Floats werden zu Base64 aus Little-Endian-`f32`, und Base64 wird zu Floats in ihrer kürzesten `f32`-Schreibweise. Base64, das keine ganze Zahl von `f32`-Werten ergibt, lässt sich nicht umwandeln: `ProviderError`. Ohne die Anfrage der App in `EncodeCtx` bleiben Vektoren, wie sie empfangen wurden. |
| `data[].object` (`embedding`) | keins | Ein anderer Wert: Form `object` am Embedding. Unbekannte Schlüssel: Extras des Embeddings. |
| `usage.prompt_tokens` | `usage.input_tokens` typisiert | Das Nutzungsobjekt bleibt in `usage.raw` erhalten. |
| `usage.total_tokens` | abgeleitet | Wird als `prompt_tokens` geschrieben, da Embeddings keine Ausgabe-Token haben; das rohe Nutzungsobjekt dieses Dialekts gewinnt. |
| `usage` `null` | Form (`verbatim`) | |
| `usage` fehlt | Form `no_usage` | Es wird kein Nutzungsobjekt erfunden, wenn der Anbieter keines gesendet hat. |
| unbekannte Schlüssel | Extras | Ein Schlüssel, der mit `header:` beginnt oder einen `.` enthält, lässt sich nicht mitführen: `ProviderError`. |

Antworten auf Generierungsanfragen lassen sich in diesem Format nicht schreiben, und die Antwort eines Anbieters wird nur für eine Embeddings-Anfrage gelesen (beides `Unsupported`, `generation response`).

## Streaming

Der Endpunkt streamt nicht. Der Stream-Encoder gibt für jedes Event `Unsupported` (`streaming`) zurück; der Stream-Decoder meldet ein `StreamEvent::Error` mit `Unsupported` (`streaming`) und danach nichts mehr.

## Fehler

Fehler haben die Fehlergestalt von OpenAI, `{"error": {message, type, param, code, misalignment}}`. `misalignment` bleibt, wenn vorhanden, mit dem ganzen Body in `KppError.raw` erhalten und wird unverändert an Apps von OpenAI Embeddings und Responses erneut gesendet. Dekodieren und Kodieren folgen denselben Tabellen wie [die Fehler von OpenAI Responses](openai-responses.md#fehler-errorresponse), und die Umsetzung teilt sich dieser Codec mit dem Responses-Codec. Hier dekodierte Fehler tragen den Ursprung `openai_embeddings`.

## Modelle

`GET /v1/models` und `GET /v1/models/{model}` haben in jeder OpenAI-API dieselbe Gestalt. Dieser Codec kodiert und dekodiert sie mit der gemeinsamen Umsetzung, die unter [OpenAI-Modelllisten](openai-models.md) beschrieben ist, mit den Fixtures in `fixtures/openai_chat/models/`. Dekodierte Extras tragen den Ursprung `openai_embeddings`.

## Anbieter mit diesem Format

Andere Anbieter als OpenAI, die Embeddings bereitstellen, zeichnen in `fixtures/openai_embeddings/providers/<id>/` auf ([Fixtures](fixtures.md)).

### Together AI

Quellen: die [OpenAI-Kompatibilität](https://docs.together.ai/docs/inference/openai-compatibility) (`embeddings.create` ist `POST /v1/embeddings`) und die [Serverless-Modelle](https://docs.together.ai/docs/serverless-models) von Together AI, gelesen am 2026-10-19, und `fixtures/openai_embeddings/providers/togetherai/`. Together AI stellt Embedding-Modelle nur auf dedizierten Endpunkten bereit; ein Schlüssel ohne einen solchen erhält einen 400 `model_not_available`. Seine Antwort hat kein `usage`, was dieser Codec bereits liest.

### OpenRouter

Quelle: die [Embeddings-Referenz](https://openrouter.ai/docs/api_reference/embeddings) von OpenRouter, gelesen am 2026-10-19, und die Live-Aufzeichnungen in `fixtures/openai_embeddings/providers/openrouter/` mit `nvidia/nemotron-3-embed-1b:free`. Das `model` der Antwort nennt das ausgelieferte Modell, nicht die angefragte ID; `usage.cost`, `usage.is_byok`, `usage.cost_details` sowie `provider` und `id` auf oberster Ebene bleiben in den Extras und kommen unverändert zurück. Ein Fehler des dahinterliegenden Anbieters kommt als 400, dessen `message` den Fehler-Body dieses Anbieters als Text enthält.

### OrcaRouter

Quelle: OrcaRouters Seite zur [OpenAI-Kompatibilität](https://docs.orcarouter.ai/native-formats/openai-compat.md), gelesen am 28.12.2026. `POST /v1/embeddings` bedient die Embedding-Modelle von OpenAI und Google unter IDs wie `openai/text-embedding-3-small`. Es ist keine Antwort aufgezeichnet: Keines dieser Modelle ist kostenlos. Ihre Antworten enthalten nie `cost_usd`, daher bepreist Kaeso sie mit dem Katalog.

### Mistral

Quellen: Mistrals [API-Referenz](https://docs.mistral.ai/api/) (`EmbeddingRequest`, `EmbeddingResponse`), gelesen am 2026-10-19, und die Live-Aufnahmen in `fixtures/openai_embeddings/providers/mistral/` mit `mistral-embed`. Mistral nimmt `encoding_format: base64` an, antwortet aber mit Gleitkommazahlen; für eine App, die base64 verlangt hat, kodiert der Codec sie als base64. Mistral lehnt OpenAIs `dimensions` und Token-IDs als Eingabe mit 422 ab und `output_dimension` bei `mistral-embed` mit 400. Diese Fehler-Bodys haben kein `error`-Objekt, daher erhalten Apps einen OpenAI-Fehler mit Mistrals Meldung, wenn der Body sie als String enthält, und sonst einen, der den Body zitiert.

### Vercel

Quellen: Vercels Seite zu [Embeddings](https://vercel.com/docs/ai-gateway/sdks-and-apis/openai-chat-completions/embeddings), gelesen am 2026-10-29, und die Live-Aufzeichnungen in `fixtures/openai_embeddings/providers/vercel/` mit `google/gemini-embedding-001` und `dimensions: 8`. Ein Vercel-Modell ist ein Embeddings-Modell, wenn KPMR ihm die Art `embedding` gibt, wie es auch Vercels Modellliste tut. `providerMetadata` der Antwort (Routing und Kosten) bleibt in den Extras und kommt unverändert zurück. Ein Konto im kostenlosen Tarif darf manche Embedding-Modelle nicht aufrufen, etwa `openai/text-embedding-3-small`, die mit 403 antworten.

### Cohere

Quellen: Coheres Seite [Compatibility API](https://docs.cohere.com/docs/compatibility-api), gelesen am 2026-10-30, und die Live-Aufnahmen in `fixtures/openai_embeddings/providers/cohere/` mit `embed-english-light-v3.0` und `embed-v4.0`. Cohere nimmt `encoding_format` `float` und `base64` an und antwortet im verlangten Format. Seine Seite nennt `dimensions` als nicht unterstützt, doch `embed-v4.0` beachtet es (`responses/recorded-embed-dimensions`, 256 Gleitkommazahlen); die v3-Modelle lehnen es mit 400 ab. Token-IDs als Eingabe lehnt Cohere mit 422 ab. Coheres Fehler-Bodys sind `{"id", "message"}`, daher erhalten Apps einen OpenAI-Fehler mit Coheres Meldung. KPMR führt kein Embed-Modell von Cohere, daher werden sie als eigene Modelle hinzugefügt, die als Embeddings senden.

### QwenCloud

Quellen: die Seite [Embedding](https://www.alibabacloud.com/help/en/model-studio/embedding) von Alibaba Cloud Model Studio, heute QwenCloud, gelesen am 2026-10-30, und die Live-Aufnahmen in `fixtures/openai_embeddings/providers/alibaba/` mit `text-embedding-v4` und `text-embedding-v3` in der internationalen Region (Singapur). QwenCloud nimmt `encoding_format` `float` und `base64` an und antwortet im verlangten Format, dazu `dimensions` aus den Größen, die jedes Modell nennt (`responses/recorded-embed-dimensions`, 256 Gleitkommazahlen); eine andere Größe erhält 400 mit diesen Größen. Ein Batch nimmt höchstens 10 Eingaben; 11 erhalten 400 (`errors/recorded-embed-batch-eleven`). Token-IDs als Eingabe erhalten 400, ein Generierungsmodell 404. Antworten tragen ein `id` auf oberster Ebene, das in den Extras bleibt. KPMR führt kein Embeddings-Modell von QwenCloud, daher werden sie als eigene Modelle hinzugefügt, die als Embeddings senden.

### Azure

Quellen: Azures [Embeddings-Anleitung](https://learn.microsoft.com/en-us/azure/foundry/openai/how-to/embeddings) und sein v1-OpenAPI-Dokument (`CreateEmbeddingRequest`), gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/azure/`, mit der Anfrage der Anleitung und dem Fehler, der live mit einem erfundenen Schlüssel beantwortet wurde. Embeddings gehen an `{endpoint}/openai/v1/embeddings` des jeweiligen Schlüssels, mit OpenAIs Körper (`input`, `model`, `dimensions`, `encoding_format`, `user`); `model` ist der Name des Deployments, der `upstream_model` des Modells, wenn es einen hat. Die Antwort der Anleitung ist gekürzt, daher ist daraus keine Antwort-Fixture gebaut.

### DeepInfra

Quellen: das [OpenAPI document](https://api.deepinfra.com/openapi.json) von DeepInfra (`OpenAIEmbeddingsIn`) und seine [Anleitung zu Embeddings](https://docs.deepinfra.com/apis/embeddings.md), gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/deepinfra/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Die Embedding-Modelle von DeepInfra wie `BAAI/bge-m3` und `Qwen/Qwen3-Embedding-8B` nehmen `encoding_format` und `dimensions` ab 32 an und füllen einen Vektor über die Größe des Modells hinaus mit Nullen. DeepInfras eigene Felder `input_type` und `task` bleiben in den Extras, und die Listen von Inhaltsteilen seiner multimodalen Modelle gehen von einer OpenAI-Embeddings-App so, wie sie geschrieben sind.

### DigitalOcean

Quellen: DigitalOceans [OpenAPI-Dokument](https://github.com/digitalocean/openapi) (`embeddings_request.yml`) bei `18ce775` und sein [Embeddings-Leitfaden](https://docs.digitalocean.com/products/inference/how-to/generate-vector-embeddings/), gelesen am 2026-12-16, und `fixtures/openai_embeddings/providers/digitalocean/`, live aufgezeichnet. Die Modelle sind die Embedding-Modelle der Wissensdatenbanken, etwa `qwen3-embedding-0.6b`, `bge-m3` und `e5-large-v2`, die `input`, `encoding_format` und `user` annehmen. Das Dokument sagt, unbekannte Felder würden abgelehnt, doch DigitalOcean nimmt sie wortlos an und beantwortet `dimensions: 256` mit allen 1.024 Werten, daher lehnt das Profil `dimensions` ab (`without_dimensions()`).

### Fireworks AI

Quellen: Fireworks' Referenz [create embeddings](https://docs.fireworks.ai/api-reference/creates-an-embedding-vector-representing-the-input-text) und sein [Embeddings-Leitfaden](https://docs.fireworks.ai/guides/querying-embeddings-models), gelesen am 2026-11-09, und `fixtures/openai_embeddings/providers/fireworks-ai/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Die serverlosen Modelle sind `qwen3-embedding-8b` (`fireworks/qwen3-embedding-8b`) und ältere Modelle unter ihren Hugging-Face-IDs wie `nomic-ai/nomic-embed-text-v1.5`; nur veränderbare nehmen `dimensions` an. Fireworks' eigene Felder `prompt_template`, `normalize` und `return_logits` bleiben Extras der Anfrage. Sein Schema hat kein `encoding_format`, daher kodiert der Codec die Floats als Base64 für eine App, die danach fragt.

### Hetzner

Quellen: Hetzners [Anleitung zu Embeddings](https://docs.hetzner.com/ai/inference-api/api-usage/embeddings/), gelesen am 2026-12-23, und `fixtures/openai_embeddings/providers/hetzner/`, live aufgezeichnet. `BAAI/bge-m3` nimmt Texte und Token-IDs an, einzeln oder mehrere, und `encoding_format`. Seine 1.024 Dimensionen sind fest: `dimensions` erhält eine 400, die das sagt (`errors/recorded-dimensions`), daher geht es so, wie die App es schreibt. Ein Text über 8.192 Token erhält vLLMs Fehler zum Kontextfenster und ein Chat-Modell hier ein reines `route not found`.

### Nebius Token Factory

Quellen: die Referenz [create embeddings](https://docs.tokenfactory.nebius.com/api-reference/inference/create-embeddings) von Nebius, gelesen am 2026-11-09, und `fixtures/openai_embeddings/providers/nebius/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Das Embedding-Modell von Nebius ist `Qwen/Qwen3-Embedding-8B`. Es nimmt `encoding_format` und `dimensions` an, und jede Antwort trägt `service_tier`, das in den Extras bleibt.

### Novita AI

Quellen: die Referenz [create embeddings](https://docs.novita.ai/api-reference/model-apis-llm-create-embeddings.md) von Novita AI, gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/novita-ai/`, daraus gebaut, mit dem live erhaltenen Fehler ohne Schlüssel. Seine Embedding-Modelle `baai/bge-m3` und `qwen/qwen3-embedding-8b` nehmen `input`, `model` und `encoding_format` (`float` oder `base64`) an; die Referenz nennt kein `dimensions`, daher lehnt Kaeso es ab (`without_dimensions()`), statt Vektoren in der vollen Größe des Modells zurückzugeben. Fehler von Novita AI kommen in seiner eigenen Form `{"code", "reason", "message", "metadata"}` und erreichen Apps in der Form von OpenAI mit der Meldung von Novita AI.

### Scaleway

Quellen: die [Generative APIs reference](https://www.scaleway.com/en/developers/api/generative-apis/) von Scaleway (`CreateEmbeddingResponse`), gelesen am 2026-11-09, und `fixtures/openai_embeddings/providers/scaleway/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Die serverlosen Modelle sind `bge-multilingual-gemma2` und `qwen3-embedding-8b`. Antworten ergänzen `id`, `created` und `usage.completion_tokens: 0`, die in den Extras bleiben. `dimensions` nimmt nur die größte Größe eines Modells an, daher beantwortet Scaleway andere Werte selbst.

### NVIDIA

Quellen: die Embedding-Referenzen von NVIDIA wie [`nvidia/nv-embedqa-e5-v5`](https://docs.api.nvidia.com/nim/reference/nvidia-nv-embedqa-e5-v5-infer), gelesen am 2026-11-10, und `fixtures/openai_embeddings/providers/nvidia/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Zu seinen Modellen gehören `nvidia/nemotron-3.5-embed-1b` und `nvidia/nv-embedqa-e5-v5`. Anfragen nehmen `input_type`, `query` oder `passage`, das die Modelle für die Suche verlangen, und `truncate`, `NONE`, `START` oder `END`; beide bleiben in den Extras und gehen unverändert. Die Fehler von NVIDIA sind Problemdokumente, die Apps in der Form von OpenAI erhalten, mit dem Inhalt von NVIDIA in der Meldung.

### SiliconFlow

Quellen: die Referenz [create embeddings](https://docs.siliconflow.com/en/api-reference/embeddings/create-embeddings) von SiliconFlow, gelesen am 2026-11-10, und `fixtures/openai_embeddings/providers/siliconflow/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Zu seinen Modellen gehören `Qwen/Qwen3-Embedding-8B`, `-4B` und `-0.6B` und `BAAI/bge-m3`. Nur die Qwen3-Modelle nehmen `dimensions` an, und eine Anfrage nimmt höchstens 32 Zeichenketten. Antworten tragen `usage.completion_tokens: 0`, das in den Extras bleibt. Die Fehler von SiliconFlow haben kein `error`-Objekt; Apps erhalten sie in der Form von OpenAI mit der Meldung von SiliconFlow.

### Cloudflare AI Gateway

Quellen: die Seite [OpenAI compatibility](https://developers.cloudflare.com/workers-ai/configuration/open-ai-compatibility/) und die [Modellseiten](https://developers.cloudflare.com/workers-ai/models/) von Workers AI, gelesen am 2026-11-14, die die Anfrage, aber keine Antwort zeigen, und `fixtures/openai_embeddings/providers/cloudflare-ai-gateway/`, live aufgezeichnet. Kaeso sendet die Anfrage an `/client/v4/accounts/{account_id}/ai/v1/embeddings`, das Konto des Schlüssels an der Stelle von `/v1`, mit dem Gateway-Header des Schlüssels, wenn er eines nennt. Die Antwort hat `object`, `data` und `model` und kein `usage`, daher schätzt Kaeso die Tokens der Anfrage. Workers AI ignoriert `dimensions` und antwortet in der vollen Größe des Modells, daher lehnt das Embeddings-Profil des Anbieters es ab (`without_dimensions()`); `encoding_format: "base64"` beantwortet es mit Gleitkommazahlen, die der Codec der App in der Kodierung gibt, die sie verlangt hat. `@cf/google/embeddinggemma-2` beantwortet diesen Pfad auch mit `input` mit 400, daher lässt Kaeso es aus dem Katalog weg, den es von KPMR liest.

### Upstage

Quellen: die [Embeddings-Referenz](https://console.upstage.ai/api/embeddings) und der [Embeddings-Leitfaden](https://console.upstage.ai/docs/capabilities/embed) von Upstage, gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/upstage/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Seine Modelle sind `solar-embedding-2-query` und `solar-embedding-2-passage` sowie die Aliase `embedding-query` und `embedding-passage` von Solar Embedding 1, die am 2026-12-31 enden. Fragen und Passagen sind getrennte Modelle mit normalisierten Vektoren aus 1.024 Dimensionen. Eine Anfrage nimmt höchstens 100 Zeichenketten. Die Referenz dokumentiert weder `dimensions` noch `encoding_format` oder `user`; Kaeso lehnt `dimensions` ab (`without_dimensions()`), da jeder Vektor die volle Größe des Modells hat.

### IONOS AI Model Hub

Quellen: die Referenz [create embeddings](https://docs.ionos.com/cloud/api-reference/ai/ai-model-hub/embeddings/create-embeddings) von IONOS und die Modellseite [BGE M3](https://docs.ionos.com/cloud/ai/ai-model-hub/models/embedding-models/bge-m3), gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/ionos/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültiges Token. Die Embedding-Modelle von IONOS wie `BAAI/bge-m3` und `Qwen/Qwen3-VL-Embedding-8B` nehmen `encoding_format`, ein vom Modell abhängiges `dimensions`, das IONOS selbst mit 400 beantwortet, wenn ein Modell es nicht annimmt, und `user` an. Fehler kommen in der eigenen `messages`-Form von IONOS, die Apps in OpenAIs Form mit der Meldung von IONOS erhalten.

### OVHcloud AI Endpoints

Quellen: das [OpenAPI document](https://oai.endpoints.kepler.ai.cloud.ovh.net/doc/bge-m3/openapi.json) von `bge-m3` (`EmbeddingParameters`), gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/ovhcloud/`, live ohne Schlüssel aufgezeichnet, der Fehler mit einem erfundenen Schlüssel. Die Embedding-Modelle von OVHcloud sind `bge-m3`, `Qwen3-Embedding-8B` und `bge-multilingual-gemma2`, das OVHcloud am 2027-01-21 einstellt. Sie nehmen `encoding_format` `float` oder `base64` an; `Qwen3-Embedding-8B` nimmt `dimensions` von 32 bis 4096 an (`responses/recorded-qwen3-dims`, je 32 Werte), und `bge-m3`, dessen Größe fest ist, beantwortet es mit 400 (`errors/recorded-bge-m3-dimensions`), daher geht das Feld so, wie es geschrieben ist. Antworten haben keine `id`. Ein falscher Schlüssel bekommt 403 mit einem bloßen `message`, was Kaeso als abgelehnten Schlüssel meldet.

### Tencent TokenHub

Quellen: die Seite [Embeddings](https://cloud.tencent.com/document/product/1823/133515) von TokenHub, gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/tencent-tokenhub/`, daraus gebaut, mit dem live erhaltenen Fehler ohne gültigen Schlüssel. Seine Textmodelle `kinfra-text-embedding-0.6b` (1024 Dimensionen) und `kinfra-text-embedding-4b` (2560) bedienen `/v1/embeddings` mit bis zu 2000 Zeichen je Text; ihre Größe ist fest, daher lehnt das Embeddings-Profil des Anbieters `dimensions` ab (`without_dimensions()`), und die Seite dokumentiert nur `float`-Vektoren. Antworten ergänzen `usage.prompt_tokens_details` mit Text-, Bild- und Video-Tokens, die in der rohen Nutzung bleiben. Die multimodalen `kinfra-vl-embedding-*` antworten unter `/v1/embeddings/multimodal` mit einem Vektor für alle Eingaben und werden nicht genutzt.

### Venice

Quellen: das [OpenAPI document](https://docs.venice.ai/swagger.yaml) und die [Embedding-Anleitung](https://docs.venice.ai/guides/features/embeddings) von Venice, gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/venice/`: eine Antwort, die die aufgezeichneten Tests eines anderen Projekts veröffentlichen, die Vektoren auf drei Werte gekürzt, und der live ohne gültigen Schlüssel erhaltene Schlüsselfehler. Die neun Embedding-Modelle von Venice bedienen `/v1/embeddings`. `dimensions` wirkt nur bei den Modellen, die eigene Dimensionen annehmen, etwa `text-embedding-qwen3-8b` und `text-embedding-3-large`; bei den anderen lehnt Venice es selbst ab, so wie Felder, die es nicht kennt, und Token-Arrays als Eingabe. Fehler kommen als `{"error": "<Text>"}` und erreichen Apps in OpenAIs Form mit der Art ihres Status.


### Jina AI

Quellen: das [OpenAPI-Dokument](https://api.jina.ai/openapi.json) von Jina AI (`info.version` `2026.10.13.1624`: `EmbeddingsV3Request`, `EmbeddingsV5Request`, `EmbeddingResponse`, `ErrorResponse`) und seine [API-Referenz](https://docs.jina.ai/api.md), gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/jina/`: Anfragen aus den Beispielen des Dokuments, aus seinem Schema gebaute Antworten, die live beantworteten Fehler zu abgelehnten Schlüsseln und die öffentliche Modellliste. Das Profil von Jina AI (`EmbeddingsProfile::JINA`) schreibt `encoding_format` als `embedding_type` (`with_encoding_as`) und lehnt eine App ab, die beide setzt, und lehnt `user` (`without_user()`) und Token-IDs als Eingabe ab (`without_token_inputs()`), die kein Schema von Jina hat; Jina prüft den Schlüssel vor dem Body, daher ließ sich nicht aufzeichnen, ob es sie selbst ablehnen würde. `dimensions` behält seinen Namen. `task`, `normalized`, `truncate`, `late_chunking` und die anderen Felder der Schemas von Jina sind Extras und werden wie geschrieben gesendet. Die Objekt-Eingaben von Jina, etwa `{"image"}`, sind keine gültige OpenAI-Eingabe und werden von diesem Codec abgelehnt. `usage.prompt_tokens` wird gelesen; bei Text ist es gleich `total_tokens`. Fehler kommen als `{"detail", "code", "request_id"}`; der Codec liest `detail` als Meldung und lässt `code` die Art bestimmen, wo er mehr sagt als der Status, daher ist `AUTHZ_INSUFFICIENT_BALANCE` (403) ein Abrechnungsfehler. Die IDs der Modellliste tragen `jina-ai/`, das Anfragen weglassen, daher ist die Liste unvollständig.

### Voyage AI

Quellen: das [OpenAPI-Dokument](https://www.mongodb.com/docs/api/doc/atlas-embedding-and-reranking-api.json) von MongoDB zur Atlas Embedding and Reranking API (Version 1.1, `/embeddings`) und die [Fehlercodes](https://docs.voyageai.com/docs/error-codes) von Voyage AI, gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/voyage/`: die Anfrage und Antwort, die die [Embedding-Anleitung](https://platform.claude.com/docs/en/build-with-claude/embeddings) von Anthropic veröffentlicht, ihre Vektoren auf die zwei gezeigten Werte gekürzt, eine base64-Antwort, aus dem Schema gebaut, und Fehler, live ohne gültigen Schlüssel beantwortet. Voyage AI lehnt jedes Feld, das es nicht kennt, mit 400 ab, daher schreibt sein Profil (`EmbeddingsProfile::VOYAGE`) `dimensions` als `output_dimension` und lehnt andere Größen als 256, 512, 1024 und 2048 ab (`with_dimensions_as`), lehnt `user` (`without_user()`) und Token-IDs als Eingabe ab (`without_token_inputs()`) und sendet `encoding_format: "float"` als nichts, da Voyage AI nur `base64` annimmt und standardmäßig Gleitkommazahlen sendet (`without_float_encoding()`). `input_type`, `truncation` und `output_dtype` sind Extras und werden wie geschrieben gesendet. Antworten enthalten nur `usage.total_tokens`, das der Codec als Eingabe-Tokens liest und das eine OpenAI-App auch als `prompt_tokens` bekommt. Fehler kommen als `{"detail": "<Text>"}` und erreichen Apps im Format von OpenAI mit diesem Text. Die Byte-Reihenfolge der base64-Vektoren von Voyage AI ist nicht dokumentiert; sie werden so weitergegeben, wie Voyage AI sie sendet.

### Baidu Qianfan

Quellen: Qianfans Referenz zu [Embeddings](https://cloud.baidu.com/doc/qianfan-api/s/qmwbl45cf), gelesen am 2026-11-14, und `fixtures/openai_embeddings/providers/qianfan/`: Anfrage und Antwort der Referenz (ohne ihre ausgelassenen Vektorwerte) und der live beantwortete Fehler zu einem abgelehnten Schlüssel. Qianfan bedient `/v2/embeddings` unter der API-Wurzel des Anbieters, nur mit `float`-Vektoren; die Größen seiner Modelle sind fest, daher lehnt das Profil `dimensions` ab (`without_dimensions()`). Antworten enthalten zusätzlich `id` und `created`, die als Extras die Rundreise machen.
