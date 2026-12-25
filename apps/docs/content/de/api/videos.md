---
title: Videos-API
description: Videos über Kaeso mit der Videos API von OpenAI machen, bei jedem Anbieter, der Videos macht.
order: 7
---

Apps machen Videos über Kaeso mit der Videos API von OpenAI und den offiziellen SDKs von OpenAI. Kaeso startet den Job beim Anbieter des Modells in dessen eigener Form, verfolgt ihn unter einer eigenen ID und antwortet in der Form von OpenAI.

```bash tab="curl"
curl https://kaeso.example.com/v1/videos \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{"model": "grok-imagine-video-1.5", "prompt": "A lighthouse at dusk, waves rolling in", "seconds": "8", "size": "1280x720"}'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(base_url="https://kaeso.example.com/v1", api_key=os.environ["KAESO_API_KEY"])

video = client.videos.create_and_poll(
    model="grok-imagine-video-1.5",
    prompt="A lighthouse at dusk, waves rolling in",
    seconds="8",
    size="1280x720",
)
if video.status == "completed":
    client.videos.download_content(video.id).write_to_file("lighthouse.mp4")
```

```ts tab="TypeScript"
import { writeFile } from "node:fs/promises";
import { setTimeout } from "node:timers/promises";
import OpenAI from "openai";

const client = new OpenAI({ baseURL: "https://kaeso.example.com/v1", apiKey: process.env.KAESO_API_KEY });

let video = await client.videos.create({
  model: "grok-imagine-video-1.5",
  prompt: "A lighthouse at dusk, waves rolling in",
  seconds: "8",
  size: "1280x720",
});
while (video.status === "queued" || video.status === "in_progress") {
  await setTimeout(5000);
  video = await client.videos.retrieve(video.id);
}
const file = await client.videos.downloadContent(video.id);
await writeFile("lighthouse.mp4", Buffer.from(await file.arrayBuffer()));
```

Fügen Sie das Videomodell zuerst dem Katalog des Projekts hinzu ([Modelle und Aliase](../console/models-and-aliases.md)). Jeder [Modellname](model-api.md#modellnamen) und jeder Alias funktioniert, wie bei jedem anderen Endpunkt.

## Endpunkte

| Methode und Pfad | Was er tut |
| --- | --- |
| `POST /v1/videos` | Startet ein Video aus einem Prompt, als JSON oder als Upload (`multipart/form-data`) mit einem Bild `input_reference` als erstem Bild (`client.videos.create`) |
| `GET /v1/videos/{video_id}` | Der Job des Videos, nachdem Kaeso den Anbieter gefragt hat, wie er steht (`client.videos.retrieve`, `client.videos.poll`) |
| `GET /v1/videos/{video_id}/content` | Die fertige Datei, mit `variant` `video` (Standard), `thumbnail` oder `spritesheet` (`client.videos.download_content`) |
| `POST /v1/videos/{video_id}/remix` | Startet ein neues Video aus einem fertigen und einem neuen Prompt (`client.videos.remix`) |
| `GET /v1/videos` | Die Videos des Projekts, mit `after`, `limit` (bis 100, standardmäßig 20) und `order` (standardmäßig `desc`) (`client.videos.list`) |
| `DELETE /v1/videos/{video_id}` | Löscht das Video (`client.videos.delete`) |
| `POST /v1/videos/edits`, `/v1/videos/extensions`, `/v1/videos/characters` | Antwortet mit 404: Diese Endpunkte gehörten zu Sora. Remixen Sie stattdessen ein Video oder erstellen Sie ein neues. |

Fehler haben das Fehlerformat von OpenAI. Der größte Anfragekörper, Uploads eingeschlossen, ist `body_limits.model_api`, standardmäßig 32 MiB ([Konfiguration](../self-hosting/configuration.md#anfrage--und-antwortkörper)).

Kaeso liest die Felder von OpenAI: `model`, `prompt`, `seconds`, `size` und `input_reference`. Eine `size` erreicht einen Anbieter, der Auflösung und Seitenverhältnis nimmt, nur wenn er beides listet, so wie `1280x720` `720p` bei `16:9` ist. Jedes andere Feld erreicht nur Together AI, das die Form von OpenAI nimmt; jeder andere Anbieter antwortet mit 400 und dem Feld in `param`.

## Wie ein Job läuft

Ein Video zu erstellen antwortet sofort mit seinem Job, `queued` oder `in_progress`, unter einer ID wie `video_06a1…`. Die ID gehört Kaeso und zeigt nie die des Anbieters.

Jeder Abruf fragt den Anbieter, wie der Job steht, solange er läuft, und behält, was er sagt. Kann der Anbieter nicht antworten, gibt der Abruf den Job so zurück, wie Kaeso ihn zuletzt gesehen hat; fragen Sie dann später noch einmal. Nach einem beendeten Job wird nie wieder gefragt. `poll` und `create_and_poll` der SDKs rufen den Job ab, bis er endet.

Eine Liste zeigt jedes Video so, wie Kaeso es zuletzt gesehen hat, ohne die Anbieter zu fragen. Ein Video gehört dem Projekt, dessen Schlüssel es gestartet hat, und ein Schlüssel des Projekts sieht es nur, wenn er das Modell des Videos nutzen darf; der Schlüssel eines anderen Projekts bekommt 404, dieselbe Antwort wie für eine ID, die es nicht gibt. Ein Video, das ein Mitglied im [Playground](../console/playground.md) startet, gehört nur ihm: Kein Schlüssel listet oder erreicht es. Wird der Anbieterschlüssel ersetzt, der ein Video gestartet hat, erreicht Kaeso den Job nicht mehr und antwortet mit 409.

Abrufe, Downloads, Löschungen und Remixe, die den Anbieter fragen, zählen wie jede Modellanfrage gegen die [Anfrageraten](../console/limits-and-budgets.md) des Schlüssels, denn jede verbraucht das Kontingent des Anbieters mit dem Schlüssel der Organisation; der Abruf eines beendeten Jobs antwortet aus Kaesos Aufzeichnung und zählt nicht.

## Ein Video herunterladen

Kaeso streamt die Datei von dort, wo der Anbieter sie aufbewahrt, ohne sie zu speichern, und reicht `Range` durch. Veo und Gemini Omni senden die Datei in ihrer Antwort; Kaeso liest sie für jeden Download neu, begrenzt durch `body_limits.provider_response` (standardmäßig 128 MiB). Einen Link auf einem anderen Host als der API des Anbieters holt Kaeso nur von öffentlichen Adressen, ganz gleich, was [`custom_providers.allowed_networks`](../self-hosting/configuration.md) öffnet, und nie mit dem Anbieterschlüssel.

Anbieter bewahren Dateien nur begrenzt auf. Wo ein Anbieter kurzlebige Links ausgibt, wie MiniMax und ElevenLabs, holt Kaeso für jeden Download einen frischen Link. Nach `expires_at` des Jobs antwortet der Download mit 404. Nur Z.ai bietet ein `thumbnail`, und kein Anbieter bietet ein `spritesheet`; die Frage danach antwortet mit 404 und `param` `variant`.

Ein Video zu löschen löscht es bei den Anbietern, die das können, Google AI Studio und der H3-API von MiniMax; überall sonst vergisst Kaeso es. Ein Video, das noch entsteht, lässt sich erst löschen, wenn es geendet hat oder vor einem Tag gestartet ist (bis dahin `400`), damit Kaeso jedes Video abrechnet, das sein Anbieter erstellt. Ein Video, das sein Anbieter nicht mehr kennt, gilt als fehlgeschlagen.

## Ein Video remixen

Ein Remix startet ein neues Video aus einem fertigen und einem neuen Prompt, beim selben Anbieter mit demselben Modell:

```python
remix = client.videos.remix(video.id, prompt="The same lighthouse in a snowstorm")
```

SpaceX remixt über seine API für Bearbeitungen, und Gemini Omni setzt die frühere Interaktion fort. Jeder andere Anbieter antwortet mit 400 und `param` `video_id`.

## Anbieter

Die Dokumentation jedes eingebauten Anbieters wurde am 2026-11-09 auf Videoerzeugung gelesen. Kaeso lehnt ein Feld, das der Anbieter des Modells nicht nimmt, vor dem Senden ab, mit dem Feld in `param`.

| Anbieter | Modelle | Bilder | Remix | Quelle |
| --- | --- | --- | --- | --- |
| SpaceX | `grok-imagine-video-1.5`, `grok-imagine-video-1.5-lite`, `grok-imagine-video` | Erstes Bild, hochgeladen oder verlinkt | Ja | [Videos](https://docs.x.ai/developers/rest-api-reference/inference/videos) |
| Google AI Studio | `gemini-omni-1.2-flash`, `gemini-omni-1.1-flash` | Erstes Bild, hochgeladen oder verlinkt | Ja | [Gemini Omni](https://aistudio.google.com/docs/omni) |
| Gemini Enterprise Agent Platform | `veo-3.1-generate-001`, `veo-3.1-fast-generate-001`, `veo-3.1-lite-generate-001`, mit einem Dienstkontoschlüssel | Erstes Bild, hochgeladen | Nein | [Veo 3.1](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/veo/3-1-generate) |
| Gemini Enterprise Agent Platform | `gemini-omni-1.2-flash`, `gemini-omni-1.1-flash-preview`, `gemini-omni-flash-preview`, mit einem Dienstkontoschlüssel | Erstes Bild, hochgeladen oder als Link `gs://`, außer bei `gemini-omni-flash-preview` | Ja | [Videos aus Text erzeugen](https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/video/generate-videos-from-text) |
| MiniMax | `MiniMax-Hailuo-2.3`, `MiniMax-Hailuo-2.3-Fast`, `MiniMax-Hailuo-02`, `MiniMax-H3` und seine Varianten | Erstes Bild, hochgeladen oder verlinkt | Nein | [Videoerzeugung](https://platform.minimax.io/docs/api-reference/video-generation-t2v) |
| Z.ai | `cogvideox-3` | Erstes Bild, hochgeladen oder verlinkt | Nein | [Video erzeugen](https://docs.z.ai/api-reference/video/generate-video) |
| OpenRouter | Seine Videomodelle, etwa `google/veo-3.1` und `alibaba/wan-3.0` | Erstes Bild, hochgeladen oder verlinkt | Nein | [Videoerzeugung](https://openrouter.ai/docs/api/api-reference/video-generation/submit-a-video-generation-request) |
| Together AI | Seine Videomodelle, etwa `ByteDance/Seedance-2.0` und `Wan-AI/wan2.7-t2v` | Erstes Bild, nur verlinkt | Nein | [Video erstellen](https://docs.together.ai/reference/create-videos) |
| ElevenLabs | `veo-3.1-generate-001`, `veo-3.1-fast-generate-001`, `bytedance-seedance-v2` und seine Varianten | Erstes Bild, hochgeladen | Nein | [OpenAPI-Dokument](https://api.elevenlabs.io/openapi.json) |
| fal | `fal-ai/veo3.1`, `kling/v4/text-to-video`, `kling/v4/image-to-video`, `alibaba/wan-3.0/text-to-video`, `alibaba/wan-3.0/image-to-video`; jedes braucht `seconds` | Erstes und letztes Bild, hochgeladen oder verlinkt, bei den Bild-zu-Video-Modellen | Nein | [Queue-API](https://fal.ai/docs/documentation/model-apis/inference/queue), das OpenAPI-Dokument jedes Modells |
| Replicate | `google/veo-3.1`, `kwaivgi/kling-v2.5-turbo-pro`; jedes braucht `seconds` | Erstes und letztes Bild, hochgeladen oder verlinkt; bis zu 3 Referenzbilder bei Veo, für 8 Sekunden in 16:9 | Nein | [HTTP-API](https://replicate.com/docs/reference/http), das Schema jedes Modells |
| OpenAI | Nein: OpenAI hat Sora am 24. September 2026 abgeschaltet, deshalb antwortet ein Modell `sora-*` mit 400 | — | — | [Abkündigungen](https://platform.openai.com/docs/deprecations) |
| Vercel | Nein: Vercel dokumentiert Video nur über sein AI SDK, nicht über HTTP | — | — | [Videoerzeugung](https://vercel.com/docs/ai-gateway/modalities/video-generation) |
| DigitalOcean | Noch nicht: `wan2-2-t2v-a14b` unter `/v1/videos`, das Kaeso noch nicht abbildet | — | — | [Multimodal inference](https://docs.digitalocean.com/products/inference/how-to/use-multimodal-inference/) |
| QwenCloud | Text zu Video und Bild zu Video mit Wan, etwa `wan3.0-video`, `wan2.7-t2v` und `wan2.6-i2v-flash` | Erstes Bild, hochgeladen oder verlinkt, bei Bild-zu-Video-Modellen und Wan 3.0 | Nein | [Videoerzeugung](https://docs.qwencloud.com/api-reference/video-generation/wan-text-to-video/create-task) |
| Anthropic, DeepSeek, Groq, Mistral, Cohere, Ollama Cloud, Moonshot, Cerebras | Vom Anbieter nicht angeboten | — | — | Die API-Referenz jedes Anbieters |
| Fireworks AI, Nebius Token Factory, SambaNova, Scaleway, Hugging Face, NVIDIA, Baseten, SiliconFlow | Nicht über Kaeso | — | — | [Unterstützte Anbieter](../concepts/supported-providers.md) |

Ein Projekt führt ein Modell für Video, wenn KPMR oder sein eigener Eintrag sagt, dass das Modell Video macht. Veo auf Gemini Enterprise Agent Platform braucht einen Dienstkontoschlüssel: Der Express-Modus listet keine Veo-Modelle, deshalb lehnt Kaeso einen Express-Schlüssel für sie ab. Auch Gemini Omni auf der Agent Platform braucht einen Dienstkontoschlüssel, weil der Express-Modus keine Omni-Modelle listet, und geht an den globalen Standort der Plattform, gleich welchen Standort der Schlüssel nennt, weil Omni nur dort angeboten wird.

Das [Mapping von OpenAI Videos](../development/kpp/openai-videos.md) und die Anbieterseiten daneben listen jedes Feld und wie jeder Anbieter es nimmt.

## Kosten und Logs

Ein Video zu starten kostet nichts. Kaeso berechnet es einmal, wenn es das Video zum ersten Mal fertig sieht: bei einem Abruf oder Download oder wenn Kaeso selbst den Anbieter fragt, was es jede Minute für jedes Video tut, nach dem seit einer Minute niemand gefragt hat, zu den Preisen des Modells aus KPMR: pro Sekunde oder pro Video, nach Auflösung, Ton und Länge, wo die Preise sich unterscheiden, und pro Million Video-Token, wo der Anbieter sie abrechnet, etwa bei Seedance. Ein Preis kann auch vom Modus abhängen, etwa `std` oder `pro` bei Kling, den Kaeso aus `mode` oder aus `providerOptions.<provider>.mode` von Vercel liest; von Stimmen, die die Anfrage nennt (`voice_list` oder `voiceList`); davon, ob die Anfrage ein Video sendet, wie ein Remix; und von Clips, die länger als eine Grenze sind, etwa 15 Sekunden bei HeyGen. Die Einstellung `sound` von Kling zählt als Ton des Videos, wenn das eigene Feld der Anfrage nichts sagt. Ohne Modus gilt der niedrigste gelistete Preis. Gemini Omni wird nach seinen Token berechnet: Eingabe und Denken zum Eingabe- und Ausgabepreis und das Video, das es erzeugt, zum Preis pro Million Video-Token, wo KPMR einen nennt, nicht zusätzlich zum Ausgabepreis. Ein gescheitertes Video kostet nichts, außer SpaceX hat es erzeugt und nach seinen Nutzungsrichtlinien zurückgehalten (`moderation_blocked`): Das [berechnet SpaceX](https://docs.x.ai/developers/pricing) wie ein fertiges. Wenn keiner der Preise des Modells in KPMR ein fertiges Video bepreist, berechnet Kaeso, was der Anbieter als Kosten nennt, wo er sie nennt: `usage.cost` von OpenRouter, `outputs.cost` von Together AI und `usage.cost_in_usd_ticks` von SpaceX. Das Anfrageprotokoll sagt dann, dass der Anbieter die Kosten gemeldet hat, und `cost_basis` im Export ist `source`. Ein passender Preis in KPMR gilt immer zuerst. Ein Video, das weder KPMR noch sein Anbieter bepreist, wird ohne Kosten geloggt.

Unter einem harten Budget hält ein Video seinen teuersten Fall von seinem Start, bis es abgerechnet oder fehlgeschlagen ist, sodass andere Anfragen dieses Geld so lange nicht ausgeben können; danach zählen stattdessen seine Kosten. Ein Video, das einen Tag nach seinem Start nicht geendet hat, endet als `failed` mit dem Fehlercode `expired`: Kaeso fragt seinen Anbieter ein letztes Mal und rechnet das Video wie gewohnt ab, wenn es bis dahin geendet hat. Anbieter rechnen ein Video ab, sobald es erstellt ist, daher kostet eines, das noch entsteht, nichts; eines, dessen Anbieter nicht gefragt werden konnte, kann abgerechnet worden sein, daher zeigt das Anfrage-Log seine Kosten als unbekannt. So oder so gibt es frei, was es vom Budget hielt. Die Anfrage-Logs zeigen den Start als `videos` oder `videos/remix`, das Ende eines Videos, auf das Kaeso nicht länger gewartet hat, als `videos/expired` mit Status 504 und das fertige Video als `videos/completed`, mit seinen Clips, Sekunden und der Auflösung sowie den Tags, dem Client, dem Alias und der Modelllinie der Anfrage, die es gestartet hat. Das Video behalten sie nie. Ein hochgeladenes Bild wird als Medientyp und Größe geloggt, solange Organisation und Projekt keine [Medien aufbewahren](../console/log-retention.md#medien-in-anfragen-und-antworten).

## Nächste Schritte

- [Playground](../console/playground.md): Ein Videomodell in der Konsole ausprobieren, bevor Sie Code schreiben.
- [Modell-API](model-api.md): Jeden Endpunkt, Header und Modellnamen nachschlagen.
- [Anfrage-Logs](../console/request-logs.md): Ein Video finden und sehen, was es gekostet hat.
- [Unterstützte Anbieter](../concepts/supported-providers.md): Sehen, welche Anbieter Kaeso aufruft und wie Sie ihre Schlüssel hinzufügen.
