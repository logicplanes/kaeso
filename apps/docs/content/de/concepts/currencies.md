---
title: Währungen
description: Wie eine Organisation Ausgaben, Preise und Budgets in ihrer eigenen Währung zeigt, während Kaeso in US-Dollar rechnet.
order: 5
---

Jede Organisation hat eine Währung, US-Dollar, solange ein Owner oder Admin keine andere setzt. Die Konsole zeigt jeden Betrag der Organisation darin: Ausgaben, Modellpreise und Ausgabenbudgets. Darunter speichert und berechnet Kaeso jeden Preis und alle Kosten in US-Dollar, damit Limits, Protokolle und die Platform API genau bleiben und sich addieren lassen, und rechnet dort zu den täglichen Kursen der Europäischen Zentralbank um, wo Menschen Beträge lesen und eingeben.

```mermaid
flowchart LR
  accTitle: Wo die Währung der Organisation hinzukommt
  accDescr: Das Gateway holt die Referenzkurse, die die EZB einmal pro Arbeitstag veröffentlicht. Anfragen werden in US-Dollar berechnet und gespeichert, und die Organisation liest Ausgaben, Preise und Budgets in ihrer eigenen Währung.
  ecb[Referenzkurse der EZB]:::outside --> gateway[Gateway]:::accent
  gateway --> stored[Ausgaben in USD gespeichert]
  stored --> shown[Ausgaben, Preise und Budgets in der Währung der Organisation]
```

## Die Währung der Organisation wählen

Unter **Einstellungen** › Ihre Organisation › **Allgemein** listet **Währung** US-Dollar und jede Währung, für die die Installation einen Kurs hat, jeweils mit ihrem Namen. Sie zu ändern braucht **Organisation bearbeiten** und landet im Audit-Log; alle Mitglieder sehen die neue Währung sofort. Eine Installation ohne Kurse bietet nur US-Dollar an und sagt, warum.

## Woher die Kurse kommen

Die Kurse sind die [Euro-Referenzkurse](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html) der Europäischen Zentralbank, etwa 30 Währungen gegen den Euro. Die EZB veröffentlicht sie an jedem Arbeitstag gegen 16:00 MEZ.

- **Täglicher Abruf.** Das Gateway holt sie im Hintergrund und prüft alle sechs Stunden erneut; ein fehlgeschlagener Abruf wird nach 15 Minuten wiederholt. Anfragen warten nie darauf.
- **Erster Abruf.** Eine Installation ohne Kurse holt die letzten 90 Tage, sodass jüngere Ausgaben zu den Kursen ihrer eigenen Tage umgerechnet werden.
- **Kurse je US-Dollar.** Ein Kurs je US-Dollar ist ein Kreuzkurs desselben Tages: der EZB-Kurs der Währung geteilt durch ihren Kurs des US-Dollar, auf 12 Nachkommastellen.
- **Behaltene Kurse.** Schlägt ein Abruf fehl, behält Kaeso seine Kurse, und die Konsole zeigt ihr Datum. Eine Währung, die die EZB nicht mehr listet, behält ihren letzten Kurs.

Instanz-Admins schalten den Abruf unter **Wechselkurse holen** in der [Instanzverwaltung](../console/instance-administration.md#installationseinstellungen-ändern) aus; die schon geholten Kurse bleiben. Betreiber lenken ihn mit `exchange_rates.url` auf einen Spiegel ([Konfiguration](../self-hosting/configuration.md#wechselkurse)).

## Ausgaben

Analysen, die Übersichten, die Aufschlüsselungen, die Anfrageprotokolle, der Playground, geteilte Links und die wöchentlichen und monatlichen Kosten-E-Mails zeigen Ausgaben in der Währung der Organisation, etwa `12,40 €`.

- **Der Kurs jedes Tages.** Ausgaben werden zum Kurs des Tages umgerechnet, an dem sie anfielen, ein Wochenende oder Feiertag zu dem des Arbeitstags davor; eine Summe addiert die Beträge der einzelnen Tage. Tage vor den ältesten Kursen nutzen den neuesten, und die Liste in den Analysen sagt, welche Kurse genutzt wurden.
- **Das Format Ihrer Sprache.** Symbol, seine Stellung und die Trennzeichen folgen Ihrer Sprache, etwa `€12.40` auf Englisch und `12,40 €` auf Deutsch.
- **Downloads.** Die CSV einer Aufschlüsselung und der CSV-Export des Anfrageprotokolls haben die Kosten in der Währung der Organisation, nach ihrem Code benannt, und daneben die Kosten in US-Dollar für die Buchhaltung.

Die Seiten der Instanz, die über Organisationen hinweg reichen, bleiben in US-Dollar.

## Preise

Preise von KPMR sind in US-Dollar; die Konsole zeigt sie zum neuesten Kurs in der Währung der Organisation.

Wo Sie Preise von Hand setzen, in den [eigenen Preisen](#projektpreise) eines Projekts und in eigenen Modellen, beginnt der Editor in der Währung der Organisation, und **Währung** nimmt jede andere Währung mit Kurs. Preise werden wie eingegeben behalten und zum neuesten Kurs in US-Dollar berechnet, also kosten 2,50 € je Million Token 2,7535 $ bei 1,1014 Dollar je Euro; umgerechnete Preise behalten neun Nachkommastellen. Eine Währung braucht einen Kurs, wenn Sie sie eingeben, und fehlt ihr Kurs später, zeigen Anfragen zu diesen Preisen unbekannte Kosten statt falscher.

## Projektpreise

Ein Projekt kann statt der Preise von KPMR eigene zahlen: einen ausgehandelten Rabatt oder einen Vertrag mit fester Abnahme bei einem Anbieter, einen internen Verrechnungssatz, die Kosten pro Token eines Modells, das Sie selbst betreiben, oder die Marge eines Wiederverkäufers. Sie stehen unter **Modelle** › **Preise** ([Preise](../console/models-and-aliases.md#preise)), in der Platform API unter `…/projects/{project}/prices` und in `kaeso price` ([Befehle](../cli/reference.md#kaeso-price)).

- **Pro Modell.** Jeder Preis, den KPMR für das Modell kennt: Eingabe, Ausgabe, Cache-Lesen und -Schreiben, Reasoning, Audio- und Bild-Token, lange Prompts sowie Preise pro Bild, Sekunde, Zeichen, Video, Suche oder Rerank-Anfrage. Ein Preis, den das Projekt offenlässt, ist der von KPMR, außer die eigenen Token-Preise des Projekts schalten die von KPMR ab, wie unten beschrieben.
- **Als Prozentsatz** des Preises von KPMR, für ein Modell oder für jedes Modell eines Anbieters, etwa 80 für 20 % Rabatt. Zuerst kommen die eigenen Preise eines Modells, dann sein Prozentsatz, dann der seines Anbieters.
- **Ab einem Beginn**: jetzt oder ein Tag bis zu fünf Jahre im Voraus, etwa der erste Tag eines Vertrags. Ein geplanter Preis lässt sich zurückziehen, bis er beginnt.
- **Mit einer Notiz**, etwa „Vertrag 2027“.

Die Reihenfolge ist **Projektpreis › Katalog von KPMR**. Ein Preis, den das Projekt ohne Preise für lange Prompts, Bilder, Audio, Reasoning oder Einheiten setzt, schaltet die von KPMR ab, sodass ein ausgehandelter Preis für jeden Prompt gilt. Nur der Preis von KPMR pro Websuche bleibt, denn Anbieter berechnen Suchen zusätzlich zu den Tokens; der eigene Preis des Projekts pro Websuche lässt umgekehrt die übrigen Preise von KPMR gelten. Die von OpenRouter gemeldeten Kosten und die Kosten, die Anbieter für Videojobs melden, sind für diese Anfragen der Preis von KPMR: Ein Prozentsatz gilt für sie, und die eigenen Token-Preise eines Projekts ersetzen sie nicht.

Alles, was die Kosten einer Anfrage berechnet, nutzt den Preis des Projekts: der Header `kaeso-cost` und `usage.cost`, das Anfrageprotokoll und seine Exporte, Analysen, Ausgabenbudgets samt dem, was laufende Anfragen halten ([wie Limits funktionieren](limits.md)), Budgetwarnungen, der Routenschritt `best: cheapest`, der Playground, Evals und Batches zum Batch-Anteil des Anbieters an diesem Preis. Ein Modell, das KPMR nicht bepreisen kann, hat einen Preis, sobald das Projekt ihn setzt, sodass ein Ausgabenbudget es zulässt.

Manche Antworten sagen, dass der Anbieter sie zu einem anderen Satz als seiner Preisliste berechnet. Kaeso multipliziert dann den Preis, den das Projekt zahlt, außer für Websuchen:

| Die Antwort sagt | Kaeso berechnet |
| --- | --- |
| `speed: "fast"` von Anthropic ([Fast Mode](https://platform.claude.com/docs/en/about-claude/pricing#fast-mode-pricing)) | Das 2-Fache des Preises |
| `inference_geo: "us"` von Anthropic ([Datenresidenz](https://platform.claude.com/docs/en/about-claude/pricing#data-residency-pricing)) | Das 1,1-Fache des Preises |
| `service_tier: "flex"` von OpenAI ([Flex Processing](https://developers.openai.com/api/docs/guides/flex-processing)) | Den halben Preis |
| `serviceTier: "flex"` von Google AI Studio ([Flex-Inferenz](https://ai.google.dev/gemini-api/docs/flex-inference)) | Den halben Preis |
| `serviceTier: "priority"` von Google AI Studio ([Priority-Inferenz](https://ai.google.dev/gemini-api/docs/priority-inference)) | Das 1,8-Fache des Preises |
| Jeder andere `service_tier` von OpenAI mit eigenen Preisen, etwa `fast` oder `priority`, oder das Advisor-Tool von Anthropic, das ein anderes Modell beantwortet | Den Listenpreis, als **Unbekannt** markiert: Der Anbieter berechnet mehr, und KPMR listet keinen Preis dafür |

Eine Komprimierung (Compaction) durch Claude zählt als eigener Aufruf, zum Preis für die Länge ihres eigenen Prompts.

Der Verlauf bleibt, wie er war. Eine Anfrage kostet den Preis, der galt, als Kaeso sie zuließ, auch wenn sich der Preis ändert, während sie läuft, und nichts schon Protokolliertes wird neu berechnet. Das Anfrageprotokoll hält für jede Anfrage fest, woher ihr Preis kam (`kpmr`, `project`, `provider` oder `source`), die Preisversion des Projekts und die Token-Preise, zu denen sie berechnet wurde. Preisänderungen von KPMR ändern nie den Preis eines Projekts; **Preise** zeigt, wenn sich der Preis von KPMR geändert hat, seit der des Projekts gesetzt wurde.

Preise festzulegen, zu planen und zu entfernen braucht **Preise verwalten** (`prices.manage`), das die Admins des Projekts haben; geben Sie es Leuten aus der Abrechnung in einer eigenen Rolle ([Rechte](rights.md)). Jede Änderung landet mit altem und neuem Preis im Audit-Log. Die Preise eines Projekts gehören ihm: Kein anderes Projekt und keine andere Organisation liest sie.

## Ausgabenbudgets

Ein Ausgabenbudget wird in der Währung der Organisation gesetzt, gezeigt und gespeichert. Kaeso prüft es zum neuesten Kurs in US-Dollar, also lehnt ein Budget von 40 € Anfragen ab, sobald die Ausgaben des Monats erreichen, was 40 € an diesem Tag wert sind. Eine neue Währung der Organisation rechnet jedes Ausgabenbudget ihrer Projekte zum neuesten Kurs auf den Cent um und schreibt jedes ins Audit-Log. Budgetwarnungen und ihre E-Mails nennen das Budget in seiner Währung.

## In der Platform API

`GET /platform/v1/orgs/{org}` liefert `currency`, und `PATCH` setzt sie. Die Nutzungs- und Zeitverlauf-Endpunkte, das Anfrageprotokoll und geteilte Links geben jede `cost` in US-Dollar und `converted_cost` in der `currency` der Organisation an. `amount` und `used` eines Ausgabenbudgets sind in seiner `currency`, und der Filter `min_cost` des Anfrageprotokolls nimmt einen Betrag in der Währung der Organisation. `GET /platform/v1/me/exchange-rates` listet die Kurse ([Platform API](../api/platform-api.md)). Das Anfrage-Log speichert Kosten auf 12 Nachkommastellen eines Dollars und die Nutzung auf 9, und ein Budget rundet jede Anfrage auf die neunte auf; ihre Summen können daher um ein Milliardstel Dollar pro Anfrage abweichen.

## Nächste Schritte

- [Organisationen und Projekte](../console/organizations-and-projects.md#organisationseinstellungen-ändern): Setzen Sie die Währung der Organisation.
- [Modelle und Aliasse](../console/models-and-aliases.md): Überschreiben Sie die Preise eines Modells.
- [Limits und Budgets](../console/limits-and-budgets.md): Setzen Sie Ausgabenbudgets in der Währung der Organisation.
