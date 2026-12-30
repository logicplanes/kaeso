---
title: Guardrails
description: Lassen Sie eigene Dienste Anfragen prüfen, bevor ein Modell sie erhält, und Antworten, bevor Apps sie erhalten.
order: 10
---

Eine Guardrail ist ein HTTP-Dienst Ihrer Organisation, den Kaeso fragt, bevor eine Anfrage an ein Modell geht, und auf Wunsch, bevor die Antwort des Modells zurückgeht. Sie kann die Anfrage durchlassen, blockieren oder ihren Text umschreiben. [Eingebaute Regeln](#eingebaute-regeln) erledigen die häufigsten Prüfungen in Kaeso selbst, ohne einen Dienst von Ihnen. Kaeso weiß, welcher Schlüssel, welches Mitglied und welches Projekt jede Anfrage gesendet hat, und das Anfrageprotokoll behält jedes Urteil.

Sie brauchen `guardrails.view`, um **Einstellungen** › Ihre Organisation › **Guardrails** zu sehen (Pfad und Query jeder Adresse sind dabei maskiert, da eine Adresse den Schlüssel Ihres Dienstes enthalten kann), und `guardrails.manage`, um vollständige Adressen zu sehen oder dort etwas zu ändern.

## Eine Guardrail hinzufügen

1. Öffnen Sie **Einstellungen** › Ihre Organisation › **Guardrails** und wählen Sie **Guardrail hinzufügen**.
2. Lassen Sie **Ihr Dienst** gewählt, und geben Sie einen Namen und die Adresse ein, an die Kaeso sendet, etwa `https://guardrail.example.com/check`. Apps sehen den Namen, wenn die Guardrail sie blockiert.
3. Wählen Sie, was sie prüft: **Anfragen**, **Antworten** oder beides. Wählen Sie für Antworten, ob gestreamte Antworten ungeprüft hinausgehen (**Ungeprüft streamen**) oder auf die Prüfung warten (**Zurückhalten und prüfen**).
4. Legen Sie das Zeitlimit fest: 2000 Millisekunden, wenn Sie es nicht ändern, höchstens 10000.
5. Wählen Sie, was geschieht, wenn die Guardrail nicht antworten kann: **Anfrage ablehnen** oder **Durchlassen**.
6. Wählen Sie **Guardrail hinzufügen** und kopieren Sie das Signaturgeheimnis. Es wird nur einmal angezeigt.

Eine Adresse in einem privaten Netz funktioniert nur, wenn die Installation ihr Netz in `guardrails.allowed_networks` erlaubt ([Konfiguration](../self-hosting/configuration.md#guardrails)). Einfaches `http` funktioniert nur in diesen Netzen, und Kaeso folgt nie einer Weiterleitung.

Das Menü einer Zeile bietet **Bearbeiten**, **Testen**, **Neues Geheimnis** und **Löschen**. **Neues Geheimnis** ersetzt das Signaturgeheimnis sofort. **Testen** sendet einen Beispiel-Prompt für den Endpunkt, den Sie wählen, oder einen Prompt und eine Antwort, so wie eine Anfrage es täte, und zeigt das Urteil; vom Beispiel wird nichts gespeichert.

## Die Projekte wählen

Eine Guardrail prüft nichts, solange kein Projekt sie nutzt. Öffnen Sie die **Einstellungen** des Projekts und klicken Sie unter **Guardrails** auf **Guardrails wählen**, oder auf den Stift, sobald es welche nutzt. Haken Sie die Guardrails an und bringen Sie sie in eine Reihenfolge: Eine Anfrage durchläuft sie von oben nach unten, und jede sieht den Text, den die vorige übrig ließ.

Nur Personen mit `guardrails.manage` in der Organisation wählen sie. Die Admins eines Projekts sehen die Liste, können aber keine Guardrail entfernen: Sie ist die Richtlinie der Organisation.

## Eingebaute Regeln

Eingebaute Regeln finden Secrets und personenbezogene Daten in einer Anfrage, ohne dass Sie einen eigenen Dienst betreiben. Wählen Sie **Guardrail hinzufügen** und dann **Eingebaute Regeln**, geben Sie ihnen einen Namen und wählen Sie, was jeder Detektor tut: **Maskieren** ersetzt jeden Wert durch einen Platzhalter wie `[EMAIL_1]`, **Blockieren** lehnt die Anfrage mit 400 ab und nennt, was gefunden wurde, nie den Wert, und **Nur zählen** lässt sie durch und zählt die Werte.

| Detektor | Findet |
| --- | --- |
| Geheimnisse und API-Schlüssel | Schlüssel der Anbieter, die Kaeso unterstützt, und Kaesos eigene `sk-kso-…`-Schlüssel, AWS-Zugriffsschlüssel-IDs, GitHub- und GitLab-Tokens als `[API_KEY_1]`; PEM-Blöcke privater Schlüssel als `[PRIVATE_KEY_1]`; JSON Web Tokens als `[TOKEN_1]` |
| E-Mail-Adressen | Adressen wie `ada@example.com`, als `[EMAIL_1]` |
| Telefonnummern | Nummern in E.164, etwa `+4930123456`, als `[PHONE_1]` |
| IBANs | IBANs, deren Mod-97-Prüfung stimmt, als `[IBAN_1]` |
| Kartennummern | 13 bis 19 Ziffern, auch mit Leerzeichen oder Bindestrichen, deren Luhn-Prüfung stimmt, als `[CARD_1]` |
| IP-Adressen | IPv4- und IPv6-Adressen, als `[IP_1]` |

Derselbe Wert erhält innerhalb einer Anfrage immer denselben Platzhalter, sodass das Modell zwei Personen weiterhin unterscheiden kann. Eine Anfrage mit mehr als 250.000 verschiedenen zu maskierenden Werten, ob in der Anfrage oder nur im Protokoll, wird abgelehnt, als hätte eine Regel sie blockiert, und das Protokoll behält nichts von ihrem Inhalt. Überschneiden sich die Werte zweier Detektoren, lehnt einer, der blockiert, die Anfrage trotzdem ab, und einer, der maskiert, maskiert seinen Wert auch in einem Wert, den ein anderer nur zählt. In einer Unterhaltung lesen die Regeln alles, was [die Tabelle unten](#was-kaeso-prüft) für Chat nennt, und ändern nur die Werte, die sie maskieren; Medien und Tool-Definitionen bleiben, wie sie sind. In anderen Anfragen lesen sie jeden Text, den [die Anfrage](#die-anfrage) aufführt; ein maskierter Wert erreicht das Modell dort als sein Platzhalter, sodass Sprachausgabe den Platzhalter spricht und ein Embedding für ihn steht.

Fügen Sie bis zu 20 eigene Muster hinzu: einen Namen aus Kleinbuchstaben, Ziffern und `_` und einen regulären Ausdruck von höchstens 500 Zeichen in der Syntax von Rusts `regex`-Crate, die in linearer Zeit zur Textlänge sucht. Ein Treffer von `order_id` wird zu `[ORDER_ID_1]`.

- **Im Anfrageprotokoll maskieren** speichert Platzhalter im [Anfrageprotokoll](request-logs.md), auch für Werte, die die Regeln nur zählen. Die Anfrage geht dann unverändert hinaus, während das Protokoll keinen Wert behält. Einträge, die schon im Protokoll stehen, bleiben, wie sie gespeichert wurden; [löschen Sie sie](log-retention.md#protokolle-löschen), wenn sie Werte enthalten, die dort nicht stehen sollen.
- **In der Antwort wiederherstellen** setzt die ursprünglichen Werte wieder ein, wo die Antwort des Modells ihre Platzhalter nennt, bevor die Antwort die App erreicht. In einem Stream hält Kaeso höchstens die Länge eines Platzhalters zurück, sodass auch einer gefunden wird, der auf zwei Teile verteilt ist. Streams erhalten ihren Text wiederhergestellt, ganze Antworten auch die Argumente ihrer Tool-Aufrufe. In Antworten ohne Text, etwa Vektoren, Bewertungen, Bildern, Audio und Video, und in der Ausgabe eines Batches wird nichts wiederhergestellt.

**Regeln testen** prüft einen Beispieltext, bevor Sie die Regeln speichern; Kaeso speichert davon nichts. Namen, Postanschriften und andere frei formulierte personenbezogene Daten brauchen ein Sprachmodell: Nutzen Sie dafür [einen eigenen Dienst](#eine-guardrail-hinzufügen). Der Inspektor zeigt, wie viele Werte jede Art fand, nie die Werte, und `kaeso_masked_values_total{detector, action}` zählt sie.

## Was Kaeso prüft

Die Anfragephase prüft jede Anfrage, die Text enthält:

| Anfrage | Text, den Kaeso prüft |
| --- | --- |
| Chat: OpenAI Chat Completions und Responses, Anthropic Messages, Gemini und der Playground | Der Systemprompt, die Nachrichten, Tool-Ergebnisse, die Argumente von Tool-Aufrufen, Zitate und der Text in Items und Feldern, die nur eine App oder ein Anbieter schreibt, etwa Ziele, Patches und Agentennachrichten von Codex, die Ergebnisse einer Suche oder eine vorhergesagte Ausgabe |
| Token-Zählungen | Dasselbe wie bei einer Chat-Anfrage |
| Embeddings | Jede Texteingabe; eine Eingabe aus Token-IDs geht ungelesen durch |
| Reranking | Die Abfrage und jedes Dokument |
| Entscheidungen | Die Eingabe sowie die Anweisungen und Beschreibungen jeder Frage |
| Bilder und Video | Der Prompt und der negative Prompt |
| Sprache und Dialog | Der zu sprechende Text, jede Zeile eines Dialogs und die Anweisungen |
| Soundeffekte und Musik | Die Beschreibung |
| Batches im OpenAI-Format | Jede Zeile einer Batch-Datei, wenn die Datei hochgeladen wird |

Ungeprüft gehen durch:

- Echtzeit-Sitzungen.
- Transkriptionen, Übersetzungen von Audio und Stimmwechsel.
- Bilder, Audio, Video und der Inhalt von Dokumenten in einer Anfrage; eine Guardrail erhält ihren Typ und ihre Größe sowie den Titel und den Kontext eines Dokuments.
- Namen, Dateinamen, IDs und Adressen in solchen Items und Feldern.
- Tool-Definitionen, das Schema einer strukturierten Antwort und Embedding-Eingaben, die als Token-IDs gesendet werden.
- Das Reasoning eines Modells in einer Anfrage oder Antwort; eine Guardrail sieht nur, dass es da ist.
- Verschlüsselte Inhalte, etwa verschlüsseltes Reasoning, Suchergebnisse oder die Ausgabe eines Codex-Hooks. Nur ihr Anbieter kann sie lesen.
- Einstellungen und Bezeichnungen neben den Nachrichten, etwa `metadata`, `user` oder der Ort einer Suche.
- Anfragen außer Chat, die keinen Text enthalten, etwa Bildvariationen; zu ihnen wird keine Guardrail gefragt.

Die Ausgabe eines Batches kommt als Datei zurück, die keine Guardrail liest. Ein Projekt, dessen Guardrails Antworten prüfen, führt deshalb keine Batches in einem der beiden Formate aus: Kaeso lehnt das Hochladen einer Batch-Datei und das Anlegen eines Batches im Format von OpenAI ab, ebenso [Message Batches](../api/message-batches.md) im Format von Anthropic. Ein Projekt, das irgendeine Guardrail nutzt, führt keine Message Batches aus, deren Anfragen ebenfalls nicht geprüft werden.

Die Antwortphase prüft nur Chat-Antworten. Die Antwort auf jede andere Anfrage geht ungeprüft durch.

Die Anfragephase läuft einmal pro Anfrage: nachdem Kaeso sie gelesen hat und weiß, dass der Aufrufer das Modell nutzen darf, und vor dem [Antwort-Cache](response-cache.md) und dem ersten Schritt einer [Alias-Route](../concepts/alias-routes.md). Eine blockierte Anfrage wird nie aus dem Cache beantwortet, der Cache bildet seinen Schlüssel aus dem Text, den die Guardrails hinterlassen, und jeder Schritt einer Route erhält den geprüften Text.

Ein Aufrufer über einer seiner Anfrageraten wird abgelehnt, bevor Kaeso die Guardrail fragt. Eine blockierte Anfrage erreicht keinen Anbieter und kostet nichts, zählt aber als Anfrage im Protokoll und für die Anfrageraten. Eine blockierte Antwort kostet, was der Anbieter für sie berechnet hat.

Die Zeilen einer Batch-Datei werden geprüft, wenn Sie die Datei hochladen, bevor sie an den Anbieter geht. Kaeso prüft zuerst, ob jede Zeile wohlgeformt ist, sodass eine fehlerhafte Datei abgelehnt wird, bevor eine Guardrail gefragt wird; dann fragt es die Guardrails nach je 16 Zeilen auf einmal. Eine blockierte Zeile lehnt die ganze Datei ab, nennt die erste solche Zeile und zählt gegen die Anfrageraten. Eine Zeile, die eine Guardrail umschreibt, wird aus der geprüften Anfrage neu geschrieben; die anderen gehen hinaus, wie Sie sie geschrieben haben. Ein Batch nimmt eine Datei nur, wenn jede Anfrage-Guardrail, die das Projekt jetzt nutzt, sie beim Hochladen geprüft hat; laden Sie eine solche Datei nach dem Hinzufügen einer Guardrail erneut hoch.

Die Antwortphase läuft auf einer ganzen Antwort, bevor Kaeso sie für die App schreibt, auch auf einer Antwort aus dem Antwort-Cache. Eine gestreamte Antwort wird nur geprüft, wenn die Guardrail Streams zurückhält: Kaeso liest dann den ganzen Stream des Anbieters, prüft ihn und streamt ihn an die App, sodass die App länger auf das erste Token wartet. Ein Stream, den der Anbieter mit einem Fehler beendet, wird so weit geprüft, wie er kam. Eine Antwort, die eine Guardrail umschreibt, geht ohne die Wahrscheinlichkeiten ihrer Token (`logprobs`) hinaus, denn diese buchstabieren den ursprünglichen Text.

## Die Anfrage

Kaeso sendet JSON an die Adresse der Guardrail:

```json
{
  "id": "req_01KA2Z8M3C0Y6V1W9T4H5J7Q2E.request",
  "phase": "request",
  "endpoint": "chat",
  "request_id": "req_01KA2Z8M3C0Y6V1W9T4H5J7Q2E",
  "organization": "org_01K9ZB2M7VQ6CG3N8R4T5W1X2Y",
  "project": "proj_01K9ZB3D1F8H2J4K6M8N0P2Q4R",
  "key": "key_01K9ZB4E2G9J3K5M7P9R1T3V5X",
  "member": "usr_01K9ZB1A6C8E0G2J4L6N8Q0S2U",
  "service_account": null,
  "model": "claude-haiku-4-5",
  "format": "anthropic_messages",
  "source": "api",
  "messages": [
    { "role": "system", "content": [{ "type": "text", "text": "Answer in one sentence." }] },
    {
      "role": "user",
      "content": [
        { "type": "text", "text": "What is in this picture?" },
        { "type": "image", "media_type": "image/png", "size": 48213 }
      ]
    }
  ]
}
```

- `phase` ist `request` oder `reply`. Eine Prüfung der Antwort fügt `reply` hinzu, eine `assistant`-Nachricht mit den Teilen der Antwort.
- `endpoint` sagt, worum die Anfrage bittet: `chat`, `token_count`, `embedding`, `rerank`, `decision`, `image`, `video`, `speech`, `sound_effect` oder `music`. Ein Dienst, der vor diesem Feld geschrieben wurde, sieht dieselben Nachrichten und Teile wie zuvor.
- `model` ist der Name, den die App gesendet hat, auch ein Alias. `format` ist das Format der App, und `source` ist `api`, `playground`, `eval`, `batch` oder `test`; ein Test nennt kein Projekt und das Format, in dem die meisten Apps seinen Endpunkt ansprechen.
- Ein Teil ist `text`, `refusal`, `tool_call` (mit `id`, `name` und `arguments` als JSON-Text), `tool_result` (mit `call_id`, `is_error` und eigenem `content`), `json`, `reasoning` oder `other`. Was nur eine App oder ein Anbieter schreibt, etwa `agent_message` von Codex, ein Zitat oder ein Feld, das Kaeso nicht kennt, ist für jeden seiner Texte ein `text`-Teil nach dem Teil, zu dem es gehört; Texte in Feldern neben den Nachrichten einer Anfrage, etwa eine vorhergesagte Ausgabe, kommen als letzte `user`-Nachricht. Bilder, Audio, Video und Dokumente sind `image`, `audio`, `video` und `document` mit ihrem `media_type` und ihrer `size` in Bytes, nie mit ihren Bytes.

Auch andere Anfragen als Chat kommen als Nachrichten an:

| `endpoint` | `messages` |
| --- | --- |
| `embedding` | Eine `user`-Nachricht mit einem `text`-Teil pro Eingabe; eine Eingabe aus Token-IDs ist `other` |
| `rerank` | Eine `user`-Nachricht mit der Abfrage, dann eine `user`-Nachricht mit einem `text`-Teil pro Dokument |
| `decision` | Die Eingabe als `user`-Nachricht mit einem `text`- oder `json`-Teil, oder ihre eigenen Nachrichten; dann eine `system`-Nachricht pro Frage mit ihren Anweisungen und Beschreibungen |
| `image`, `video` | Eine `user`-Nachricht mit dem Prompt und, wenn es einen gibt, dem negativen Prompt |
| `speech`, `sound_effect`, `music` | Die Anweisungen als `system`-Nachricht, wenn es welche gibt, dann eine `user`-Nachricht mit dem Text und jeder Zeile eines Dialogs |

## Die Antwort

Die Guardrail antwortet mit einem JSON-Objekt und einem 2xx-Status:

```json
{ "action": "allow" }
```

```json
{ "action": "block", "message": "Customer data can't go to a model.", "category": "pii" }
```

```json
{
  "action": "replace",
  "category": "pii",
  "messages": [
    { "role": "system", "content": [{ "type": "text", "text": "Answer in one sentence." }] },
    {
      "role": "user",
      "content": [
        { "type": "text", "text": "What is in this picture?" },
        { "type": "image", "media_type": "image/png", "size": 48213 }
      ]
    }
  ]
}
```

- `category` ist bei jeder Aktion optional und wird im Protokoll gespeichert, höchstens 64 Zeichen.
- `message` ist optional; Kaeso hängt sie an den Fehler der App an, höchstens 300 Zeichen.
- `replace` sendet die Nachrichten zurück, die Kaeso gesendet hat, mit denselben Rollen und Teilen in derselben Reihenfolge. Kaeso übernimmt ihren Text, die Argumente von Tool-Aufrufen und Tool-Ergebnisse und lässt Medien, IDs und Namen, wie sie waren. Für eine Antwort enthält `messages` die eine `assistant`-Nachricht. Ein zurückgehaltener Stream lässt sich nicht umschreiben.

Kaeso ignoriert Felder, die es nicht kennt. Eine Antwort, die keine dieser ist, ein Status außer 2xx, ein `replace` anderer Form oder keine Antwort innerhalb des Zeitlimits gilt als Fehler: Dann entscheidet die Einstellung **Bei einem Fehler** der Guardrail.

## Die Signatur prüfen

Kaeso signiert jede Anfrage wie eine Zustellung nach [Standard Webhooks](https://www.standardwebhooks.com). Die Header `webhook-id`, `webhook-timestamp` und `webhook-signature` tragen die ID der Zustellung, die Zeit in Unix-Sekunden und `v1,` gefolgt vom base64-kodierten HMAC-SHA256 von `id.timestamp.body`. Der Schlüssel ist das Signaturgeheimnis ohne sein Präfix `whsec_`, aus base64 dekodiert. Jede Bibliothek für Standard Webhooks prüft das; lehnen Sie Anfragen ab, deren Zeitstempel älter als einige Minuten ist.

## Was Apps sehen

Eine blockierte Anfrage erhält 400 im eigenen Format der App, mit der Fehlerart für Inhaltsfilter; Coheres Rerank-Format schreibt sie wie Cohere als 498 und das Format von ElevenLabs als `bad_prompt`. Die Meldung nennt die Guardrail und fügt ihren Grund an, etwa „The guardrail `PII check` blocked this request: Customer data can't go to a model.“ Eine blockierte Antwort sagt stattdessen „blocked the model's reply“. Kaeso fällt nicht auf einen anderen Schritt einer Route zurück, da jeder Schritt dieselbe Anfrage erhielte.

Scheitert eine Guardrail, die bei Fehlern ablehnt, erhält die App 503, in den OpenAI-Formaten 500: „The guardrail `PII check` could not check this request, so Kaeso refused it; try again shortly.“

Jede geprüfte Antwort trägt `kaeso-guardrails`, eine Structured-Field-Liste mit einem Eintrag pro Guardrail: ihrem Namen, `phase`, `action`, `category`, `failure` und `dur` in Millisekunden. Das Hochladen einer Batch-Datei trägt sie nicht, da sie viele Zeilen haben kann.

```http
kaeso-guardrails: "PII check";phase=request;action=replace;category="pii";dur=18
```

Das [Anfrageprotokoll](request-logs.md) zeigt dasselbe im Inspektor unter **Guardrails**, und der Filter **Guardrail** findet Anfragen, die eine Guardrail durchließ, blockierte oder umschrieb. `kaeso_guardrail_runs_total{phase, action}` und `kaeso_guardrail_duration_seconds{phase}` zählen sie in den [Metriken](../self-hosting/monitoring.md).

## Nächste Schritte

- [Anfrageprotokolle](request-logs.md): Finden Sie die Anfragen, die eine Guardrail blockierte oder umschrieb.
- [Ablauf einer Anfrage](../concepts/request-flow.md): Sehen Sie, wo Guardrails zwischen den Prüfungen des Gateways laufen.
- [Fehler](../api/errors.md): Lesen Sie die Fehler, die Apps erhalten, wenn eine Guardrail eine Anfrage ablehnt.
