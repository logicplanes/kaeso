---
title: Echtzeit-Sitzungen
description: Sprechen Sie über Kaeso per WebSocket mit den Echtzeitmodellen von OpenAI, mit Limits, Protokollen und Kosten.
order: 3
---

Kaeso bedient die Realtime-API von OpenAI über WebSocket, `GET /v1/realtime?model=…`, für die Echtzeit-Modelle von OpenAI wie `gpt-realtime-2.1`. Die Echtzeit-Clients der OpenAI-SDKs funktionieren unverändert mit Kaeso:

```python
import os
from openai import OpenAI

client = OpenAI(base_url="https://kaeso.example.com/v1", api_key=os.environ["KAESO_API_KEY"])

with client.realtime.connect(model="gpt-realtime-2.1") as connection:
    connection.session.update(session={"type": "realtime", "output_modalities": ["text"]})
    connection.conversation.item.create(
        item={
            "type": "message",
            "role": "user",
            "content": [{"type": "input_text", "text": "Say hello in one short sentence."}],
        }
    )
    connection.response.create()
    for event in connection:
        if event.type == "response.output_text.delta":
            print(event.delta, end="")
        elif event.type == "response.done":
            break
```

## So läuft eine Sitzung

- **Schlüssel.** Senden Sie den Kaeso-Schlüssel als `Authorization: Bearer`. Ein Browser, dessen WebSocket keine Header setzen kann, sendet ihn im Subprotokoll `openai-insecure-api-key.<Schlüssel>` neben `realtime`; Kaeso antwortet mit `realtime` und gibt den Schlüssel nie weiter. Kaeso öffnet den Socket bei OpenAI mit dem OpenAI-API-Schlüssel des Projekts, der die App nie erreicht. Ein ChatGPT-Konto kann keine Sitzungen öffnen, also braucht das Projekt einen API-Schlüssel für OpenAI.
- **Modell.** Nennen Sie das Modell in `model`; ein Socket ohne Modell erhält 400. Der Name läuft wie bei jeder Anfrage durch den Katalog des Projekts und den Modellzugriff des Schlüssels. Ein Alias funktioniert: Seine Route wählt ein Modell und weicht aus, solange die Sitzung öffnet, und das Modell, dessen Socket öffnet, bedient die ganze Sitzung. Ein [Bestes-Schritt](../concepts/alias-routes.md#bestes) nimmt seine Zweige in der Reihenfolge der Route, da Sitzungen nicht gemessen werden. Ein `session.update` darf nur dieses Modell nennen oder den Namen, mit dem die Sitzung geöffnet wurde. Jedes andere erhält ein `error`-Ereignis, wird nicht gesendet, und die Sitzung läuft weiter.
- **Limits.** Eine Sitzung zählt als eine Anfrage für die Anfrageraten des Schlüssels, auch wenn ihr Alias ausweicht. Beim Öffnen reserviert Kaeso eine Antwort im ungünstigsten Fall: das Ausgabelimit des Modells und den Rest seines Kontextfensters, zu den Audiopreisen. Das sind die Limits von KPMR, wenn ein Projekt niedrigere gesetzt hat, da OpenAI nicht an diese gebunden ist. Ein Budget mit weniger Spielraum lehnt die Sitzung mit 429 ab.
- **Während sie läuft.** Nach jeder Antwort und alle 30 Sekunden rechnet Kaeso an, was die Sitzung verbraucht hat: in der Nutzung des Tages und in ihren Budgets. Andere Anfragen und Sitzungen unter denselben Budgets sehen es sofort. Ist ein hartes Ausgabenbudget aufgebraucht, sendet Kaeso ein `error`-Ereignis mit `insufficient_quota` und schließt die Sitzung. Es schließt sie auch, wenn ihr Schlüssel deaktiviert, gelöscht wird oder abläuft. Eine Sitzung endet, wenn sie `upstream.stream_idle_timeout` lang untätig ist, nach einer Stunde oder wenn Kaeso neu startet.
- **Ereignisse.** Ereignisse gehen zwischen der App und OpenAI so durch, wie sie geschrieben sind. Kaeso liest jedes Ereignis in beiden Richtungen als JSON-Objekt mit einem `type` und höchstens 16 MiB; eines, das das nicht ist, beendet die Sitzung. Binäre Nachrichten werden abgelehnt.
- **Fehler.** Was Kaeso vor dem Öffnen des Sockets ablehnt, kommt über HTTP im Fehlerformat von OpenAI zurück. Danach sendet Kaeso ein `error`-Ereignis, `{"type": "error", "error": {"type", "code", "message", "param", "event_id"}}`, dessen `event_id` das Ereignis der App nennt, auf das es antwortet. Endet die Sitzung damit, schließt Kaeso mit 1008 bei dem, was die App beheben kann, sonst mit 1011. Die eigenen `error`-Ereignisse von OpenAI erreichen die App mit maskierten Schlüsselfragmenten.
- **Protokoll und Kosten.** Das [Anfrageprotokoll](../console/request-logs.md) zeigt eine Sitzung als eine Anfrage `realtime` mit ihren Tokens, den Sekunden gesendeten und empfangenen Audios, ihrer Dauer und ihren Kosten. Die Kosten sind die Summe der Nutzung jedes `response.done` zu den Preisen von KPMR, also Text-, Audio- und gecachte Tokens in der Eingabe und Text- und Audio-Tokens in der Ausgabe, und der [Transkription der Eingabe](#transkription-der-eingabe). Ein Modell, das nach der Länge seiner Sitzung bepreist ist, etwa GPT Live 1, kostet seinen Preis pro Sekunde, solange die Sitzung läuft, und wird mit dem Rest alle 30 Sekunden abgerechnet. Mit eingeschalteter Inhaltsprotokollierung behält der Eintrag die Anweisungen der Sitzung, den Text, den die App gesendet hat, und die Transkripte von OpenAI, nie Audio. Die letzte Antwort ist seine Antwort. `kaeso-log-content: off` hält den Inhalt einer Sitzung heraus, wie bei jeder Anfrage.

### Eine Antwort, die mit der Sitzung abbricht

OpenAI berechnet, was es von einer Antwort erzeugt hat, auch wenn die App die Sitzung mittendrin schließt. Endet eine Sitzung, während OpenAI antwortet, egal wer sie beendet, bricht Kaeso die Antwort ab und wartet bis zu 3 Sekunden auf die Zahlen von OpenAI, nachdem der Socket der App geschlossen ist. Kommen keine, zählt Kaeso die Antwort selbst: das Audio und den Text, die es an die App weitergegeben hat, was die App seit der Antwort davor hinzugefügt hat, und die Tokens dieser Antwort davor als aus dem Cache gelesen. Das Protokoll kennzeichnet die Nutzung dann als geschätzt.

### Transkription der Eingabe

OpenAI berechnet die Transkription von Eingabe-Audio (`audio.input.transcription`) zum Preis des Transkriptionsmodells, außerhalb von `response.done`. Kaeso zählt zu den Kosten der Sitzung, was jedes Transkript zum KPMR-Preis dieses Modells kostet, aber nicht dessen Tokens zu den Tokens der Sitzung, denn sie gehören einem anderen Modell. Der Prozentsatz, den ein Projekt vom Katalogpreis zahlt, gilt auch dafür; eigene Preise des Projekts für das Modell der Sitzung nicht. Hat KPMR für das Transkriptionsmodell keinen Preis, sind die Kosten der Sitzung unbekannt. Hat der Schlüssel oder das Mitglied eine Modellliste, muss das Transkriptionsmodell darin stehen, sonst erhält das `session.update`, das es nennt, ein `error`-Ereignis; ohne Liste muss es nicht im Projekt sein.

## Was Kaeso nicht bedient

Kaeso bedient diese Teile der Realtime-API nicht und beantwortet sie mit 400 im OpenAI-Format:

| Nicht bedient | Wie eine App danach fragt |
| --- | --- |
| WebRTC | `POST /v1/realtime/calls` |
| Kurzlebige Client-Secrets | `POST /v1/realtime/client_secrets`, `/v1/realtime/sessions`, `/v1/realtime/transcription_sessions` oder ein Secret `ek_…` als Schlüssel |
| SIP | `/v1/realtime/calls/{call_id}/accept`, `reject`, `refer` und `hangup` oder `call_id` in der Adresse des Sockets |
| Reine Transkriptionssitzungen | `session.update` mit `"type": "transcription"`, beantwortet mit einem `error`-Ereignis |
| Übersetzungssitzungen | `/v1/realtime/translations` |
| Die Beta-Schnittstelle | `OpenAI-Beta: realtime=v1` oder das Subprotokoll `openai-beta.realtime-v1` |
