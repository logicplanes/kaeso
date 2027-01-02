---
title: Eigene Anbieter
description: Fügen Sie einen eigenen Server, etwa ein selbst betriebenes vLLM oder einen internen Proxy, als Anbieter Ihrer Organisation hinzu.
order: 18
---

Ein eigener Anbieter ist ein Server, den Ihre Organisation selbst hinzufügt, etwa ein selbst betriebenes vLLM, Ollama, LM Studio, TGI oder SGLang oder ein interner Proxy. Kaeso ruft ihn in den API-Formaten auf, die es schon übersetzt. Apps erreichen seine Modelle wie die jedes [unterstützten Anbieters](../concepts/supported-providers.md), aus jedem Format und nach denselben Regeln.

## Eigenen Anbieter hinzufügen

1. Öffnen Sie unter **Anbieter** den Reiter **Eigene Anbieter** und wählen Sie **Eigenen Anbieter hinzufügen**.
2. Wählen Sie, was auf dem Server läuft, etwa **vLLM**, **Ollama** oder **LM Studio** ([Server-Software](model-servers.md#server-software)), oder **Anderer Server oder Proxy**.
3. Geben Sie die **Basis-URL** des Servers ein, etwa `https://vllm.example.com/v1`, und seinen **API-Schlüssel**. Lassen Sie den Schlüssel leer für einen Server, der keinen nimmt.
4. Wählen Sie **Einstellungen erkennen**. Kaeso fragt den Server, wie es ihn aufruft ([was Kaeso erkennt](#was-kaeso-erkennt)).
5. Prüfen Sie, was Kaeso gefunden hat: den **Name**, die **ID**, die **Basis-URL**, den **Server**, das **API-Format** und **Weitere API-Formate**, ob er **Liefert auch Embeddings** oder **Zählt Tokens** und wie er seinen **Schlüssel** nimmt. Ändern Sie, was nicht stimmt.
6. Wählen Sie **Eigenen Anbieter hinzufügen**. Kaeso prüft die geänderten Einstellungen mit dem Server, fügt dann den Anbieter hinzu und speichert den Schlüssel als seinen Anbieter-Schlüssel.

Ohne das Recht **Anbieter-Schlüssel hinzufügen** nutzt Kaeso den Schlüssel nur, um die Einstellungen zu erkennen; jemand mit dem Recht fügt ihn unter **Anbieter-Schlüssel** hinzu ([Anbieter-Schlüssel](provider-keys.md)). Zuletzt fügen Sie die Modelle des Anbieters einem Projekt hinzu ([seine Modelle hinzufügen](#seine-modelle-hinzufügen)).

Die **ID** beginnt mit dem Host des Servers, bei einer Adresse wie `localhost`, `10.0.0.5` oder `host.docker.internal` mit dem Namen seiner Software, und folgt dem Namen, bis Sie sie ändern. Modellnamen beginnen mit ihr, etwa `research-vllm/llama-3.3-70b`, und sie ändert sich nie. Eine ID besteht aus Kleinbuchstaben und Ziffern mit einzelnen Bindestrichen dazwischen, höchstens 40 Zeichen. Sie darf nicht die ID eines eingebauten Anbieters sein und auch nicht die eines Anbieters in [KPMR](../kpmr/index.md), denn Kaeso könnte diesen Anbieter später aufnehmen. Jede Organisation hat ihre eigenen IDs, zwei Organisationen können also beide ein `research-vllm` haben.

Kaeso hängt den Pfad des Formats an die Basis-URL an, etwa `/v1/chat/completions`, wie bei jedem Anbieter. Deshalb entfernt es ein abschließendes `/v1` oder einen eingefügten Endpunkt, etwa `/v1/chat/completions`, und ergänzt `https://` bei einer Adresse ohne Schema. Ein Pfad vor `/v1` bleibt: `https://proxy.example.com/llm/v1` erhält Anfragen unter `https://proxy.example.com/llm/v1/chat/completions`. Ein Server, dessen API nicht unter `/v1` liegt, lässt sich noch nicht hinzufügen; nur [Entscheidungen](#entscheidungen) haben einen eigenen Pfad.

## Was Kaeso erkennt

Kaeso findet die Einstellungen mit Anfragen, die nichts kosten. Es fragt die Modellliste des Servers ab, `GET /v1/models`, mit dem Schlüssel als `Authorization: Bearer` und als `x-api-key`. Dann sendet es einen leeren Body an den Pfad jedes Formats, den ein Server ablehnt, bevor er etwas erzeugt oder berechnet.

| Einstellung | Wie Kaeso sie findet |
| --- | --- |
| Schlüssel | Die Art, die die Modellliste annimmt; eine Liste in der Form von Anthropic bevorzugt `x-api-key`. Ohne Schlüssel **Kein Schlüssel**. |
| API-Format | Die Form der Liste und der Pfad, der antwortet: `/v1/chat/completions`, `/v1/responses` oder `/v1/messages`. Ein Server mit Chat Completions erhält es, auch wenn er auch Responses hat. Ein Server, der seine Modelle in der Form von Anthropic auflistet, erhält Messages. Er erhält Chat Completions, wenn dieser Pfad antwortet und seine Liste in der Form von OpenAI in `supported_endpoint_types` sagt, dass einige der Modelle nur Chat Completions annehmen und keines nur Messages. |
| Weitere API-Formate | Welche der anderen Pfade mit demselben Schlüssel antworten. Lehnen einige `x-api-key` ab und nehmen mehr von ihnen `Authorization: Bearer`, verwendet Kaeso das für alle. |
| Liefert auch Embeddings | Ob `/v1/embeddings` antwortet. |
| Zählt Tokens | Ob `/v1/responses/input_tokens` oder `/v1/messages/count_tokens` antwortet, für Responses und Messages. |
| Server | Nur bei **Anderer Server oder Proxy**: der Besitzer, den die Modellliste nennt, etwa `vllm` oder `sglang`, der `server`-Header, etwa der von llama.cpp, oder ein kostenloses GET an einen Endpunkt der Software selbst: `/api/version` bei Ollama, `/info` bei Text Generation Inference und `/version` bei LocalAI. Ohne Treffer **Anderer Server oder Proxy**. |
| Modelle | Die IDs, die die Liste nennt, mit dem Kontextfenster und dem Ausgabelimit, die sie angibt. |

Einen Server ohne Modellliste findet Kaeso über den Pfad, der antwortet. Erreicht Kaeso den Server nicht, lehnt er den Schlüssel ab oder antwortet er in keinem Format, das Kaeso spricht, sagt der Dialog das neben dem Feld, das Sie korrigieren, und nichts wird hinzugefügt.

## Format wählen

Kaeso wählt das Format, das es erkennt. Wenn Sie es ändern, wählen Sie das Format, in dem Ihr Server antwortet:

| Ihr Server | API-Format |
| --- | --- |
| vLLM, Ollama, LM Studio, TGI, SGLang und die meisten OpenAI-kompatiblen Server | OpenAI Chat Completions |
| Ein Server oder Proxy mit OpenAIs `POST /v1/responses` | OpenAI Responses |
| Ein Server oder Proxy mit Anthropics `POST /v1/messages` | Anthropic Messages |

Ein Server kann in mehr als einem Format antworten ([ein Gateway mit mehreren Formaten](#ein-gateway-mit-mehreren-formaten)). Neben den Formaten geben Sie an, was er noch bedient:

- **Liefert auch Embeddings.** An, wenn der Server `POST /v1/embeddings` im Format von OpenAI beantwortet. Seine Embedding-Modelle bedienen dann `/v1/embeddings`.
- **Zählt Tokens.** Nur Responses und Messages haben einen Endpunkt für Token-Zählungen, `/v1/responses/input_tokens` und `/v1/messages/count_tokens`. Lassen Sie es nur an, wenn Ihr Server ihn beantwortet. Bei mehreren Formaten hat jedes seinen eigenen Schalter. Ist er aus, beantwortet Kaeso Zählanfragen für seine Modelle mit einer eigenen Schätzung ([Token-Zählung](../concepts/providers.md)).

Bei **Anderer Server oder Proxy** spricht Kaeso das reine Format. Es weiß, wie jeder eingebaute Anbieter von seinem Format abweicht, etwa welche Felder Mistral ablehnt, aber das kann es von Ihrem Server nicht wissen. Ein Feld, das Ihr Server nicht annimmt, kommt als Fehler Ihres Servers zurück. Bei Software, die Kaeso kennt, passt es Anfragen an wie bei einem eingebauten Anbieter ([Server-Software](model-servers.md#server-software)). Ein Feld, das das Format nicht tragen kann, lehnt Kaeso ab wie bei jedem Anbieter ([was Kaeso ablehnt](../concepts/format-translation.md#was-kaeso-ablehnt)).

### Ein Gateway mit mehreren Formaten

Ein Gateway antwortet oft in mehr als einem Format, etwa in Anthropic Messages für seine Claude-Modelle und in OpenAI Chat Completions für die übrigen. Haken Sie die anderen unter **Weitere API-Formate** an. Alle Formate teilen sich die Basis-URL und die Art, wie der Schlüssel gesendet wird. Ein Server, der seinen Schlüssel für eines davon anders nimmt, braucht dafür deshalb einen zweiten eigenen Anbieter.

Jedes Modell gibt unter **Sendet als** an, in welchem Format Kaeso es sendet, gleich welches Format die App verwendet. Ein Modell, das Sie hinzufügen, beginnt mit dem **API-Format** des Anbieters. Sagt die Liste des Anbieters in `supported_endpoint_types`, welche Formate ein Modell annimmt, beginnt es mit einem davon: Claude-Modelle mit Anthropic Messages, die übrigen mit dem ersten, das der Anbieter hat.

Wählen Sie ein anderes **API-Format**, wechseln die Modelle, die im alten gesendet wurden, in jedem Projekt zum neuen, und das Audit-Log sagt, wie viele es waren. War das neue unter **Weitere API-Formate** angehakt, nimmt das alte dort seinen Platz ein, und kein Modell wechselt.

Um eines der **Weiteren API-Formate** auszuschalten, ändern Sie zuerst die Modelle, die darin gesendet werden. Bis dahin lehnt Kaeso die Änderung ab und nennt eines davon.

## Medien-APIs

Ein eigener Anbieter kann unter seiner Basis-URL auch die Medien-APIs von OpenAI bedienen. Schalten Sie jede ein, die Ihr Server beantwortet; Kaeso sendet die Anfragen dieser API für die Modelle des Anbieters dann dorthin, im Format von OpenAI:

| Schalter | Ihr Server beantwortet | Apps rufen auf |
| --- | --- | --- |
| **Bedient Bilder** | `POST /v1/images/generations` und `/v1/images/edits` | die [Images API](../api/images.md) |
| **Bedient Sprache** | `POST /v1/audio/speech` | Sprache der [Audio API](../api/audio.md) |
| **Bedient Transkriptionen** | `POST /v1/audio/transcriptions` und `/v1/audio/translations` | Transkriptionen und Übersetzungen der Audio API |
| **Bedient Videos** | die Videos API von OpenAI unter `/v1/videos` | die [Videos API](../api/videos.md) |

Ein neuer Anbieter für Server-Software, die Kaeso kennt, beginnt mit den APIs, die diese Software dokumentiert: LocalAI mit Bildern, Sprache und Transkriptionen, Xinference mit Bildern, Sprache und Transkriptionen und vLLM mit Transkriptionen. Die Erkennung probiert sie nie aus, weil eine Testanfrage ein Bild oder einen Ton erzeugen würde. Ist eine API aus, lehnt Kaeso die Modelle des Anbieters dafür mit 400 ab und sagt, dass ein Admin sie einschaltet. Ein Medienmodell eines eigenen Anbieters braucht seine Modalitäten und einen Preis pro Einheit, etwa pro Bild oder pro Minute Audio ([seine Modelle hinzufügen](#seine-modelle-hinzufügen)).

## Entscheidungen

Ein eigener Anbieter kann auch Entscheidungen treffen: Ja/Nein-, Auswahl- und Bewertungsfragen beantworten ([Decisions-API](../api/decisions.md)). Die Erkennung schaltet Entscheidungen nie ein, denn um es herauszufinden, müsste Kaeso eine Frage stellen, die ein gehosteter Server abrechnet. Schalten Sie **Bedient Entscheidungen** ein und geben Sie an, wie Ihr Server sie annimmt:

- **Format für Entscheidungen.** **System One**, das Format von TypeSafe mit einem `state` und einer Map von `questions`, oder **OpenAI Decisions**, mit einem `input` und einer Liste von `questions`.
- **Pfad für Entscheidungen.** Wohin unter der Basis-URL Kaeso sie sendet. Er beginnt als `/v1/systemone` oder `/v1/decisions`, und jeder Pfad geht, etwa `/decisions/v1/systemone`.
- **Bilder.** Nur für System One: **In einer assets-Map**, wie TypeSafe sie nimmt; **Im state**, als Bildteile, wie OpenRouter und Perplexity sie nehmen; **In einer images-Liste**, einer `images`-Liste von Data-URLs auf oberster Ebene, wie Cloudflare, vLLM und llama.cpp sie nehmen; oder **Keine Bilder**, womit Anfragen mit Bildern abgelehnt werden, bevor etwas gesendet wird. OpenAI Decisions hat einen eigenen Platz für Bilder.

Apps rufen die Entscheidungsmodelle des Anbieters dann in jedem der drei Formate auf, unter `/v1/decisions`, `/v1/systemone` oder `/v1beta/decisions`, und Kaeso schreibt jede Anfrage im gewählten Format. Fügen Sie ein solches Modell mit **Entscheidungen** unter **Ausgaben**, seinen Eingaben und seinem Eingabepreis hinzu ([Entscheidungsmodelle](models-and-aliases.md#entscheidungsmodelle)). Solange Entscheidungen ausgeschaltet sind, lässt sich ein solches Modell nicht hinzufügen, und Anfragen an eines scheitern mit 400: „The custom provider `…` has no Decisions API turned on; an org admin turns it on under Providers.“

| Server | Format für Entscheidungen | Pfad für Entscheidungen | Bilder |
| --- | --- | --- | --- |
| vLLM ab 0.32 | System One | `/v1/systemone` | In einer images-Liste |
| llama.cpp | System One | `/v1/systemone` | In einer images-Liste |
| Ollama ab 0.35 | System One | `/v1/systemone` | Keine Bilder |
| LM Studio ab 0.4.26 | System One, oder OpenAI Decisions unter `/v1/decisions` | `/v1/systemone` | Keine Bilder |
| Nace (Drex) | System One | `/v1/systemone` | In einer assets-Map |
| Liquid | System One | `/decisions/v1/systemone` | In einer images-Liste |
| Inception (Mercury Decide) | System One | `/v1/decisions` | Keine Bilder |

Eine Zeile mit **Keine Bilder** steht für einen Server, dessen Platz für Bilder Kaeso noch nicht kennt; Anfragen mit Bildern werden abgelehnt, statt dorthin gesendet zu werden, wo der Server sie verwerfen würde. Microsoft Foundry bedient Microsoft-Decision-1 in System One unter `/providers/microsoft/v1/systemone`, mit dem Namen der Bereitstellung als Modell-ID und ohne Bilder. Es nimmt seinen Schlüssel nur in einem Header `api-key` oder als Token von Microsoft Entra ID, und ein eigener Anbieter kann noch keines von beiden senden; Foundry lässt sich daher nicht hinzufügen.

## Server-Software

Ein eigener Anbieter, der seinen **Server** nennt, etwa Ollama, vLLM oder llama.cpp, bekommt die Eigenheiten dieser Software bei jeder Anfrage berücksichtigt. [Selbst betriebene Modellserver](model-servers.md) listet die Server, die Kaeso kennt, ihre Ports und Schlüssel, und wie Sie einen Server auf dem Rechner des Gateways erreichen.

## Was Kaeso nicht wissen kann

KPMR kennt Ihren Server nicht, und eine Modellliste nennt nur wenige Werte eines Modells. Wenn Sie ein Modell hinzufügen, trägt Kaeso ein, was es findet, und Sie geben den Rest an:

- **Preise.** Ein- und Ausgabepreis, Cache-Preise, wenn der Server zwischengespeicherte Tokens meldet, und ein Preis pro Websuche, wenn das Modell im Web sucht. Bei einem Anbieter, der seine [Server-Software](model-servers.md#server-software) nennt, beginnen sie bei `0`, denn die Software berechnet nichts pro Token; setzen Sie eigene, um Budgets mit der Hardware zu belasten. Nennt ein Gateway in seiner Modellliste Preise, trägt Kaeso diese ein ([Preise aus der Liste](#preise-aus-der-liste)). Einen Preis aus KPMR trägt es nie ein, denn das ist der eines anderen Anbieters. Es berechnet jede Anfrage zu diesen Preisen und hält Budgets an ihnen fest ([Limits und Budgets](limits-and-budgets.md)). Setzen Sie `0` für einen Server, den Sie nicht pro Token bezahlen.
- **Limits.** Das Kontextfenster und das Ausgabelimit, aus der Modellliste oder sonst vom gleichnamigen Modell in KPMR. Die Liste nennt das Ausgabelimit so, wie OpenRouter es schreibt (`max_completion_tokens`, auch unter `top_provider`). Das Kontextfenster nennt sie so, wie OpenRouter und LM Studio es schreiben (`context_length`), wie vLLM, SGLang und TabbyAPI (`max_model_len`), wie llama.cpp (`meta.n_ctx`, der Kontext, mit dem der Server läuft) und wie Docker Model Runner (`dmr.context_window`). Kaeso nutzt sie für Budgets und um das Ausgabelimit zu ergänzen, das Messages verlangt.
- **Fähigkeiten.** Eingaben, Ausgaben, Tool-Aufrufe, Reasoning, strukturierte Ausgabe, Temperatur und Aufwandsstufen, vom gleichnamigen Modell in KPMR. Eine Anfrage, die eine Fähigkeit braucht, die das Modell nicht hat, lehnt Kaeso ab, bevor es Ihren Server aufruft.

Diese Werte bleiben, wie Sie sie setzen. Nichts aktualisiert sie später.

### Preise aus der Liste

Kaeso liest Preise in einer Form, der von [OpenRouters Modellliste](https://openrouter.ai/docs/api-reference/models/get-models), die auch Gateways wie OrcaRouter nutzen: `pricing.prompt` und `pricing.completion` als Dezimalzahl in Textform, in US-Dollar pro Token. Dazu kommen die Cache-Preise, der Preis pro Websuche aus `web_search`, in US-Dollar pro Suche, und höhere Preise für lange Prompts aus `overrides` oder `tiers`. Unter jedem übernommenen Wert sagt der Dialog, dass er aus der Liste des Anbieters stammt. Sie können jeden ändern, bevor Sie das Modell hinzufügen.

Ein Preis in der falschen Einheit wäre eine falsche Rechnung, daher übernimmt Kaeso keinen Preis, wenn die Einheit zweifelhaft ist:

- Die Preise sind Zahlen statt Text, der Eintrag nennt eine Einheit oder eine andere Währung als US-Dollar, oder ein Preis ist `-1`, was für einen wechselnden Preis steht.
- Ein Modell der Liste würde mehr als 1.000 $ pro Million Tokens kosten. Dann zählt die Liste in einer anderen Einheit, und keiner ihrer Preise wird übernommen.
- Der Preis liegt mehr als das 50-Fache über oder unter dem Preis desselben Modells in KPMR, oder er ist `0` bei einem Modell, das dort etwas kostet. Gilt das für die meisten Modelle, die KPMR kennt, wird keiner der Preise der Liste übernommen.
- Das Modell hat einen Preis pro Anfrage, der nicht 0 ist.

Nur der Preis pro Websuche bleibt weg, wenn er kein Text ist, `0` oder `-1` lautet oder über 1 $ liegt, was für tausend Suchen steht.

Manche Listen nennen weitere Preise, etwa für Bilder, die ein Modell erzeugt, oder nach Tageszeit. Kaeso nennt die, die es nicht zählen kann.

## Seine Modelle hinzufügen

Wählen Sie auf der Seite **Modelle** eines Projekts **Modelle hinzufügen**. Eigene Anbieter stehen in der Anbieterliste neben den eingebauten. Wählen Sie Ihren, und der Dialog fragt die Modellliste des Servers ab, `GET /v1/models`, mit dem Schlüssel des Projekts. Er listet die IDs, die der Server nennt und die der Katalog noch nicht hat.

Wählen Sie eine ID oder **Modell-ID eingeben** und prüfen Sie dann die Werte des Modells. Kaeso trägt die Limits ein, die die Liste angibt, und die Werte des Modells, das KPMR unter demselben Namen führt, ohne Groß- und Kleinschreibung und einen Besitzer vor dem `/`: `meta-llama/Llama-3.3-70B-Instruct` übernimmt die von `meta-llama/llama-3.3-70b-instruct`. Die Preise prüfen Sie, oder Sie geben sie ein, wenn die Liste keine nennt. Bei einem Anbieter, der seine Server-Software nennt, beginnen sie bei `0`. Schlägt die Liste fehl, sagt der Dialog warum, und Sie geben die ID ein. Modelle hinzuzufügen erfordert im Projekt das Recht **Modelle verwalten** ([Modelle und Aliasse](models-and-aliases.md)).

Apps rufen das Modell dann bei seinem Namen auf, mit der ID des Anbieters davor:

```bash tab="curl"
curl https://kaeso.example.com/v1/chat/completions \
  -H "Authorization: Bearer $KAESO_API_KEY" \
  -H "content-type: application/json" \
  -d '{
    "model": "research-vllm/llama-3.3-70b",
    "messages": [{"role": "user", "content": "Write a haiku about gateways."}]
  }'
```

```python tab="Python"
import os
from openai import OpenAI

client = OpenAI(
    base_url="https://kaeso.example.com/v1",
    api_key=os.environ["KAESO_API_KEY"],
)
completion = client.chat.completions.create(
    model="research-vllm/llama-3.3-70b",
    messages=[{"role": "user", "content": "Write a haiku about gateways."}],
)
print(completion.choices[0].message.content)
```

```ts tab="TypeScript"
import OpenAI from "openai";

const client = new OpenAI({
  baseURL: "https://kaeso.example.com/v1",
  apiKey: process.env.KAESO_API_KEY,
});
const completion = await client.chat.completions.create({
  model: "research-vllm/llama-3.3-70b",
  messages: [{ role: "user", content: "Write a haiku about gateways." }],
});
console.log(completion.choices[0].message.content);
```

Der Header `kaeso-provider` der Antwort, die Anfrageprotokolle und die Nutzung nennen den Anbieter bei seiner ID. Die Metriken der Installation zählen alle eigenen Anbieter als `custom`.

### Ein Embedding-Modell hinzufügen

Ein Anbieter, der **Liefert auch Embeddings**, beantwortet `/v1/embeddings` mit seinen Embedding-Modellen. Fügen Sie eines wie jedes andere Modell hinzu und setzen Sie seine **Ausgaben** auf **Embeddings** und **Sendet als** auf **OpenAI Embeddings**. Es braucht seine Eingaben, seinen Kontext und seinen Eingabepreis, aber kein Ausgabelimit; setzen Sie den Ausgabepreis auf `0`. Über die [Platform API](../api/platform-api.md) sieht dasselbe Modell so aus:

```bash
curl -s "https://kaeso.example.com/platform/v1/orgs/$ORG/projects/$PROJECT/models" \
  -H "Authorization: Bearer $KAESO_PLATFORM_KEY" \
  -H "content-type: application/json" \
  -d '{
    "provider": "research-vllm",
    "model_id": "bge-m3",
    "custom": true,
    "overrides": {
      "input_modalities": ["text"],
      "output_modalities": ["embedding"],
      "context_limit": 8192,
      "input_price": "0",
      "output_price": "0",
      "egress_dialect": "openai_embeddings"
    }
  }'
```

## Adressen, die Kaeso erreicht

Kaeso prüft die Adresse jeder Verbindung zu einem eigenen Anbieter nach der DNS-Auflösung, nicht nur beim Hinzufügen. Es lehnt private, Loopback-, Link-Local- und Cloud-Metadaten-Adressen ab, etwa `10.0.0.5`, `127.0.0.1` und `169.254.169.254`, außer die Installation erlaubt das Netz. Reines `http` erreicht nur die Netze, die die Installation erlaubt. Kaeso folgt keinen Weiterleitungen eines eigenen Anbieters und ruft ihn ohne Proxy auf.

Einen Anbieter mit einer solchen Adresse hinzuzufügen schlägt fehl mit „`base_url` zeigt auf eine Adresse, die diese Installation nicht erlaubt.“ Bei `localhost` und `host.docker.internal` sagt Kaeso, was stattdessen funktioniert ([einen Server auf dem Rechner des Gateways erreichen](model-servers.md#einen-server-auf-dem-rechner-des-gateways-erreichen)). Wird eine Adresse später nicht mehr erlaubt, schlagen ihre Anfragen mit 502 fehl: „The custom provider `…` is at an address this install does not allow; ask its operator.“ Betreiber erlauben Netze mit `KAESO_CUSTOM_PROVIDERS_ALLOWED_NETWORKS` ([Konfiguration](../self-hosting/configuration.md#eigene-anbieter)).

> [!WARNING]
> Wer eigene Anbieter verwalten darf, entscheidet, wohin Kaeso die Schlüssel des Anbieters und die Prompts Ihrer Apps schickt. Geben Sie das Recht nur Personen, denen Sie beides anvertrauen würden.

## Eigenen Anbieter ändern oder löschen

Wählen Sie einen Anbieter, um sein Sheet zu öffnen: sein Server, seine Basis-URL, seine API-Formate, wie sein Schlüssel gesendet wird, was er noch bedient und wie viele Schlüssel und Modelle er hat. Das Menü eines Anbieters hat **Bearbeiten** und **Löschen**. Bearbeiten ändert alles außer der ID. Eine neue Basis-URL, Schlüsselart oder ein neues Format setzt die [Verfügbarkeit](models-and-aliases.md#verfügbarkeit) seiner Modelle auf **Nicht geprüft** zurück. Bevor ein Anbieter **Kein Schlüssel** nehmen kann, löschen Sie seine Schlüssel.

Einen Anbieter zu löschen löscht auch seine Anbieter-Schlüssel und seine Modelle im Katalog jedes Projekts, mit ihren Aliassen. Anfragen nach diesen Modellen schlagen ab dann fehl. Der Dialog sagt, wie viele Schlüssel und Modelle in wie vielen Projekten wegfallen, und das Audit-Log behält, was entfernt wurde.

## Zum eingebauten Anbieter wechseln

Kaeso nimmt manchmal einen eingebauten Anbieter für einen Dienst auf, den Sie als eigenen Anbieter aufrufen, wie bei Hetzner und OrcaRouter. Beide können nebeneinander laufen, sodass Sie Schritt für Schritt wechseln und nichts verlieren:

1. Lassen Sie Apps die Modelle über einen [Alias](aliases.md) oder mit dem Anbieter davor nennen, etwa `mein-hetzner/zai-org/GLM-5.3`. Solange zwei Anbieter ein Modell mit derselben ID haben, schlägt eine Anfrage, die nur die ID nennt, mit 400 fehl.
2. Fügen Sie unter **Anbieter** einen Schlüssel für den eingebauten Anbieter hinzu. Der Schlüssel, den Sie heute nutzen, funktioniert.
3. [Fügen Sie in jedem Projekt die Modelle des eingebauten Anbieters hinzu](models-and-aliases.md#modelle-hinzufügen). Ihre Preise, Limits und Reasoning-Stufen kommen aus [KPMR](../kpmr/index.md), Sie geben sie also nicht mehr selbst ein; wenn Sie eigene Preise gesetzt hatten, etwa einen Rabatt, setzen Sie sie erneut.
4. Nehmen Sie die neuen Modelle überall auf, wo die alten oder der eigene Anbieter genannt sind: in den Modellzugriff von Schlüsseln, Mitgliedern, [Gruppen](groups.md) und Dienstkonten und in [Limits und Budgets](limits-and-budgets.md). Ein Limit, das nur den eigenen Anbieter nennt, verschwindet, wenn Sie ihn löschen.
5. Stellen Sie die Aliasse auf die neuen Modelle um, oder setzen Sie das neue Modell an die erste Stelle und behalten das alte als Fallback, bis Sie sicher sind. Apps, die den Anbieter nennen, ändern `mein-hetzner/…` in `hetzner/…`.
6. Löschen Sie den eigenen Anbieter, wenn das [Anfrageprotokoll](request-logs.md) keine Anfragen mehr an ihn zeigt.

Ein OrcaRouter, den Sie als eigenen Anbieter hinzugefügt haben, etwa mit der ID `orca-router`, wechselt auf demselben Weg und mit dem Schlüssel, den Sie schon haben. Der eingebaute Anbieter sendet jedes Modell in dem Format, das zu ihm passt. Ein Anbieter ersetzt so die zwei, die Sie vielleicht für zwei Formate hinzugefügt haben.

Anfragen, Nutzung und Kosten von vorher behalten den Namen des eigenen Anbieters. Ein eingebauter Anbieter lehnt Felder ab, die seine API annimmt, ohne etwas damit zu tun, und die ein eigener Anbieter weitergibt; die [Hinweise zu Anbietern](../concepts/provider-notes.md) nennen sie.

## Wenn Kaeso einen Anbieter mit derselben ID aufnimmt

Eine spätere Version von Kaeso könnte einen eingebauten Anbieter aufnehmen, dessen ID Ihre Organisation schon nutzt. In Ihrer Organisation behält Ihr eigener Anbieter die ID: Seine Schlüssel und Anfragen gehen weiter an Ihren Server, nie an den neuen Anbieter. Die Liste markiert ihn mit **Ersetzt** und dem Namen des eingebauten Anbieters.

Um stattdessen den eingebauten Anbieter zu nutzen, löschen Sie Ihren eigenen Anbieter und fügen dann Schlüssel und Modelle für den eingebauten hinzu.

## Rechte

| Aktion | Recht |
| --- | --- |
| Eigene Anbieter und ihre Basis-URLs sehen | **Eigene Anbieter ansehen** |
| Eigene Anbieter hinzufügen, bearbeiten und löschen | **Eigene Anbieter verwalten**, mit einer kürzlichen Anmeldung |

Inhaber und Admins haben beide, Entwickler und Prüfer können ansehen. Jeder in der Organisation sieht den Namen eines eigenen Anbieters in Anbieterlisten, aber nicht seine Basis-URL. Schaltet die Installation eigene Anbieter aus, behält die Organisation sie, aber Anfragen nach ihren Modellen schlagen fehl mit „Custom providers are turned off on this install, so `…` cannot be called.“

## Nächste Schritte

- [Anbieter-Schlüssel](provider-keys.md): Fügen Sie den Schlüssel hinzu, den Ihr eigener Anbieter nimmt.
- [Modelle und Aliasse](models-and-aliases.md): Fügen Sie seine Modelle mit Preisen und Limits einem Projekt hinzu.
- [Konfiguration](../self-hosting/configuration.md#eigene-anbieter): Erlauben Sie die Netze, die eigene Anbieter erreichen dürfen.
