---
title: Konsole
description: Wie die Web-Konsole Daten liest, Rechte prüft, ihren Code lädt und Fehler zeigt.
order: 2
---

Die Konsole ist eine statische React-App in `apps/console`, ausgeliefert unter der Domain des Gateways. Ihr Sitzungscookie ist deshalb ein First-Party-Cookie, und sie braucht kein CORS; nur Web-Apps, die die Modell-API aus einem Browser aufrufen, brauchen ihre Origins in `KAESO_CORS_ALLOWED_ORIGINS`. Die Konsole hält nichts außer dem HttpOnly-Cookie, das das Gateway setzt. Listen, Filter, Zeiträume und geöffnete Details stehen in der Adresse, sodass sich Links teilen lassen und die Zurück-Taste funktioniert.

| Teil | Wo |
| --- | --- |
| Routen, Loader und Seiten | `src/routes`, `src/features` |
| Der Client der Platform API, typisiert aus `openapi.json`, und seine Abfragen | `src/api` |
| Sitzung, Rechte und Routen-Guards | `src/auth` |
| Der App-Rahmen, die Seitenleiste, die Befehlspalette und die Tastenkürzel | `src/shell` |
| Zusammenstellungen aus Bibliotheksteilen, die nur die Konsole braucht | `src/kaeso` |
| Die Sprachen und ihre Kataloge | `src/i18n` |
| Geldbeträge, Zeiträume, Beschriftungen und andere Werte, wie die Konsole sie schreibt | `src/format` |
| Generatoren, die Stacks, Beispieldaten, die Übersetzungsprüfung, Budgets und Lizenzen | `scripts` |
| Die Lint-Regeln für reine Layout-Klassen und übersetzten Text | `eslint` |
| Die End-to-End-Suite | `e2e` |
| Mock-Anbieter, Identitätsanbieter, Releases und Hauptschlüssel des Entwicklungs-Stacks | `stack` |

## Regeln

- **Nur die Platform API**, und jeder Aufruf über den Client in `src/api`. Was die API nicht kann, wird nicht gezeigt, und nichts wird vorgetäuscht.
- **Das Gateway kann von einem früheren Release sein.** Ein Update tauscht zuerst die Konsole aus. Bis das neue Gateway gesund ist, bis zu 10 Minuten später, antwortet der neuen Konsole also das alte. Eine Seite kommt deshalb mit einer Antwort zurecht, der ein Feld dieses Releases fehlt, und mit einem Endpunkt, den es noch nicht gibt: Sie lässt den Teil weg oder zeigt, was sie vorher gezeigt hat. Nach den Typen aus der `openapi.json` ist ein solches Feld immer da, sonst weist also nichts darauf hin. Behalten Sie diesen Ersatz drei Releases lang: Der Release-Workflow öffnet die Seiten der Konsole mit den Gateways der letzten drei ([Gateways nebeneinander](updates.md#gateways-nebeneinander)).
- **Rechte kommen von der API, nie geraten.** Organisationsrechte kommen aus `auth/session`, Projektrechte aus `GET …/projects/{project}/my-rights` und Name, Beschreibung, Kategorie und Voraussetzungen jedes Rechts aus `GET orgs/{org}/rights`. Ein `403` ist endgültig: Ein Bereich, den jemand nicht sehen darf, ist ausgeblendet, ebenso jede Aktion, für die das Recht fehlt. Eine Einstellung, die jemand lesen, aber nicht ändern darf, bleibt sichtbar und gesperrt, mit dem Namen des Rechts und dem Hinweis, wer es vergeben kann (`useNeedsRight`). **Ansehen als** zeigt Administratoren die Konsole mit den Rechten eines anderen Mitglieds oder einer Rolle; solange es aktiv ist, lehnt der Client jede Änderung ab.
- **Auch Anbieter kommen von der API.** Name, Schlüsselseite, Schlüsselpräfix und Formate jedes Anbieters kommen aus `GET orgs/{org}/providers`, das die Route der Organisation einmal lädt und eine Stunde lang behält. Die Konsole nennt keinen Anbieter in ihrem Code, also erscheint ein Anbieter, den das Gateway hinzufügt, ohne neue Konsole. Eine ID, die das Gateway nicht mehr listet, etwa in alten Protokollen, erscheint als die ID mit großem Anfangsbuchstaben.
- **Keine Geheimnisse im Browser.** Die Konsole liest das Sitzungscookie nie, und sie zeigt Geheimnisse von Schlüsseln einmal und speichert sie nie. `localStorage` enthält nur die letzte Organisation und das letzte Projekt, die letzte Seite jedes Bereichs der Seitenleiste, die zuletzt geöffneten Projekte und wie viele Zeilen sie einnahmen, zuletzt geöffnete Einträge, die IDs angehefteter Projekte, das Theme, die Sprache, Breite und Zustand der Seitenleiste, Spalten und Dichte der Anfrageprotokolle, die noch nicht gesendeten Prompts des Playgrounds, die Version, deren Banner geschlossen wurde, ob eines über der Übersicht stand und die ID des Kontos, das diesen Browser nutzt. `sessionStorage` enthält das Token einer Einladung oder der Zugriffsanfrage eines Agenten, den Code eines Geräts oder die Anmeldung einer Kaeso-App samt der dort eingegebenen E-Mail-Adresse nur, während sich die Person anmeldet, um darauf zu antworten, und dazu, wie weit die zuletzt verlassenen Seiten gescrollt waren. Andere Tokens aus Links und die Geheimnisse, die eine Mutation zurückgibt, bleiben im Speicher und werden verworfen, sobald sie verwendet sind oder ihr Dialog geschlossen ist.
- **Dialoge öffnen frisch.** Alles, was ein Dialog hält, lebt in einer Komponente, die bei jedem Öffnen neu eingehängt wird: in einem `DialogScope` oder nur gerendert, solange der Dialog offen ist. Dazu gehören Felder, der Schritt, ein Ergebnis oder ein einmal gezeigtes Geheimnis. Ein Sheet für eine Zeile zeigt nie die Daten einer anderen.
- **Tokens in Links stehen im Fragment.** Die Konsole liest `location.hash` einmal, ruft die API auf und ersetzt die Adresse durch eine ohne Fragment.
- **Jedes sichtbare Element stammt aus `@logicplanes/kaeso-ui`**, und `className` enthält nur Layout: Margin, Breite, Grid, Flex, Gap und Position. `pnpm lint` setzt das mit den Regeln in `apps/console/eslint/kaeso.js` durch.
- **Jedes Wort in drei Sprachen**, über `t()` ([Übersetzungen](../translations.md#die-konsole)).
- **Beschreibungen sind ein Satz, der auf eine Zeile passt.** Die Grenze hängt vom Ort ab. Eine Einstellungszeile erlaubt 60 Zeichen (50 neben einem Eingabefeld), ein Abschnitt oder eine Seite 80 (70 neben Aktionen). Ein Dialog erlaubt 100, ein leerer Zustand 90 und ein Toast 60. `src/copy.test.ts` prüft Zeilen, Abschnitte, Seiten, Dialoge, Dialogschritte und leere Zustände in jeder Sprache, Deutsch und Chinesisch mit 15 % Spielraum, und `src/toast-copy.test.ts` prüft Toasts auf dieselbe Weise.

## Daten

Jedes Lesen ist eine TanStack-Query-Abfrage mit der Anfrage als Schlüssel, und jede Änderung ist eine Mutation, die alles invalidiert, was sie berührt, dazu das Audit-Log.

- **Der Client** in `src/api/client.ts` ist `openapi-fetch` mit den Typen, die `pnpm --filter kaeso-console generate` aus `openapi.json` nach `src/api/generated` schreibt. Die Skripte `dev`, `build`, `typecheck`, `test` und `e2e` der Konsole führen den Generator zuerst aus, und seine Ausgabe wird nie committet. Der Client sendet das Sitzungscookie und macht aus jedem Fehlschlag einen `ApiError` mit `type`, `message` und `param` der API sowie der `kaeso-request-id` (`src/api/errors.ts`).
- **Listen** blättern mit Cursorn (`src/api/paging.ts`), und **Exporte** sind gestreamte Downloads (`src/api/download.ts`).
- **Suchparameter.** Jede Route prüft ihre Suchparameter in einer Funktion, die `validateSearch` und `Route.useSearch({ select })` der Seite gemeinsam nutzen. Ein Wert, den eine Seite nicht kennt, fällt auf ihren Standard zurück.
- **Aktualität** (`src/query.ts`). Daten aus dem Cache erscheinen sofort und werden im Hintergrund neu geladen. Wie lange eine Antwort als aktuell gilt, hängt davon ab, was sie ändert (`src/api/fresh.ts`): Nutzung, Anfrage- und Audit-Logs, Ausgaben und letzte Nutzung ändern sich mit jeder Anfrage und gelten eine Minute lang als aktuell; alles andere ändert sich nur, wenn jemand es ändert, und gilt fünf Minuten lang als aktuell, sofern die Abfrage keine eigene Zeit setzt, wie die Organisation, ihre Projekte, Modelle und Anbieter-Schlüssel mit einer Minute. Eine Änderung in der Konsole lädt sofort neu, was sie betrifft. Eine wieder geöffnete Seite, über einen Link oder Zurück, zeigt ihre Daten sofort und fragt nur nach, was älter ist. Die Sitzung gilt eine Minute lang als aktuell und wird beim Fokus und jede Minute neu geprüft. Eine lange Liste lädt beim Fokus nur neu, solange eine Seite von ihr geladen ist; wer zum Fenster zurückkehrt, lädt also nie jede Seite neu, durch die er gescrollt hat. Eine Änderung lädt nur neu, was sie betrifft: Die Organisation selbst hat den Schlüssel `["orgs", org, "view"]`, sodass ihr Neuladen die Listen in der Organisation in Ruhe lässt. Änderungen und Client-Fehler werden nie wiederholt, andere fehlgeschlagene Lesevorgänge zweimal.

## Styling

Die Konsole hat keine eigenen Styles, abgesehen vom Umriss einer Seite, den `index.html` zeigt, bis die erste Seite gezeichnet ist: das Board einer Übersicht, die Zeilen einer Liste mit dem, was darüber steht, oder nur der Name, genau wie `src/shell/page-pending.tsx` ihn für eine Seite zeichnet, die länger braucht. `@logicplanes/kaeso-ui` liefert jedes sichtbare Element und das Stylesheet, und der Code der Konsole nutzt Tailwind nur für Layout, aus derselben Token-Skala. Ein Vite-Plugin liefert zwei Skripte, die vor dem ersten Zeichnen laufen, als eine Datei aus, `theme-init.js`: das der Bibliothek, das das Theme setzt, und `src/boot.js` der Konsole, das diesen Umriss markiert, sofort fragt, wer angemeldet ist, und die Daten anfordert, die schon die Adresse der Seite nennt. Nach der Nutzung fragt es erst, wenn eine Antwort das Recht darauf genannt hat. Ändert sich die erste Frage einer Seite, ändert sie sich auch in `src/boot.js`; `first-load/early.spec.ts` schlägt fehl, wenn eine doppelt oder umsonst gestellt wird. `src/api/early.ts` gibt der Konsole jede dieser Antworten einmal und verwirft sie, wenn die Sitzung endet. Beide Skripte kommen als Datei, sodass die Content Security Policy kein Inline-Skript erlaubt. Die Policy verlangt außerdem Trusted Types für Skripte und erlaubt keine Trusted-Types-Policy, sodass kein Code eine Zeichenkette in HTML oder ein Skript verwandeln oder eine Policy anlegen kann, die das täte. Der Dev-Server der End-to-End-Tests liest diese beiden Regeln aus dem `Caddyfile` des Images und sendet sie ebenfalls.

## Bundles

Der Router teilt die Routen auf (`autoCodeSplitting`), sodass der Code einer Seite mit der Seite lädt. Der Build schreibt Importe aus `@logicplanes/kaeso-ui` auf die Einstiegspunkte der einzelnen Komponenten um und jedes `icons.name` auf den Import genau dieses Icons (`uiEntryImports` in `vite.config.ts`). Eine Seite bringt dann nur die Komponenten und Icons mit, die sie zeichnet. Was beim Öffnen einer Seite geschlossen ist, also ein Dialog, der Inhalt eines Sheets oder ein verborgener Tab, importiert die Seite nicht: `onPress` und `onTab` in `src/shell` laden es beim ersten Öffnen. `Reach` um die Schaltfläche oder Liste holt es schon vorher: still, sobald die Seite nichts mehr zu laden hat, oder wenn ein Zeiger, ein Finger oder der Fokus dort ist.

Was das erste Zeichnen nicht braucht, lädt bei Gebrauch:

- Der Toaster
- Die Befehlspalette
- Der Dialog für eine erneute Anmeldung
- Die Liste der Tastenkürzel
- „Organisation erstellen“
- Die Menüs der Seitenleiste
- Tooltips
- Der Kalender der Datumsauswahl
- Die Suchliste hinter einem Filter oder einer Modellauswahl

Die Menüs der Seitenleiste und die Suchlisten laden, sobald die Seite ihre Antworten hat, die Hinweise und der Kalender, sobald sie untätig ist, und alle, wenn jemand sie berührt (`src/shell/still.ts`), damit sie sich beim ersten Klick sofort öffnen. Danach kommen die Seiten, die jemand wahrscheinlich als Nächstes öffnet, eine nach der anderen und nach den Rechten der Person (`src/shell/next-pages.tsx`), aber nicht auf einem Gerät, das Daten spart, oder über eine 2G-Verbindung. Die Kacheln der Übersichten und der Analysen sowie die Anmeldeschritte nach der E-Mail-Adresse laden zusammen mit den Daten, auf die sie warten. Eine Seite startet ihre Daten im Loader ihrer Route, den der Router ausführt, sobald jemand auf einen Link zu ihr zeigt, ihn fokussiert oder berührt; so sind die Daten meist schon da, wenn die Seite öffnet. Ein Loader fragt nur nach dem, wonach die Seite mit den Rechten der Person selbst fragt, und wartet nicht darauf, hält den Seitenwechsel also nie auf. Anfrageprotokolle und Audit-Logs lesen ihre Filter in einem eigenen Modul (`src/api/queries/route-prefetch.ts`), das nur diese Routen laden, und die Analysen ermitteln in `src/kaeso/analytics/ask.ts`, was sie abfragen, ebenso wie die Seite selbst. Die Konto-, Organisations- und Instanzeinstellungen starten die Daten ihrer Seiten jeweils im Loader ihres Layouts (`src/api/queries/settings-prefetch.ts`), und die Seitenleiste der Einstellungen startet sie, sobald ein Zeiger oder Finger einen Link erreicht.

`pnpm build` schlägt fehl, wenn das erste Zeichnen einer Route ihre Obergrenze in `scripts/budget.mjs` überschreitet oder Seitencode aus `src/features` in den Einstiegspunkt gerät. So kommen Sie wieder darunter:

- Importieren Sie in eine Routendatei nur Typen aus ihrer Seite. Der Routenbaum steckt im Einstiegspunkt, ein Wert-Import zieht die Seite also in jede Seite.
- Geben Sie Code, den der Einstiegspunkt importiert, den aber erst spätere Seiten nutzen, ein eigenes Modul.
- Laden Sie, was das erste Zeichnen nicht braucht, erst bei Gebrauch oder sobald die Seite untätig ist.
- Setzen Sie einen solchen Teil in `Late` (`src/shell/late.tsx`) statt in Reacts `Suspense`. In einem Tab aus der Zeit vor einem Update gibt es seine Datei nicht mehr; `Late` lässt dann nur den Platz dieses Teils frei und bietet an, neu zu laden, während der Fehler sonst die Seite oder die ganze Konsole mitnimmt.
- Die eigenen Dateien einer Route laden über `src/shell/route-file.ts`, das der Build an die Stelle von `lazyRouteComponent` des Routers setzt. Für eine Datei, die sich nicht laden lässt, lädt der Router die Konsole neu. WebKit bricht Dateien aber auch ab, wenn jemand die Seite verlässt. Deshalb wird jede zweimal angefragt, und solange es sie auf dem Server noch gibt, wartet das Neuladen fünf Sekunden. Aus demselben Grund werden auch die Teile einer Übersicht, die nach ihr laden (`lazy-ready.tsx`), und die Listener des Rahmens zweimal angefragt.

Deutsche und chinesische Texte laden ebenso nach Route: Der Einstiegspunkt enthält keine, die ersten Texte einer Sprache laden vor dem ersten Zeichnen, und jede Route bringt die Texte mit, die ihr Code zeigen kann ([Kataloge nach Route](../translations.md#kataloge-nach-route)).

Die Prüfung zählt das gzip-komprimierte JavaScript, das eine Route zuerst lädt, auf Englisch und, mit den Texten, die sie zuerst laden, auf Deutsch und Chinesisch. Jeden Inhalts-Hash in einem Dateinamen misst sie als Platzhalter gleicher Länge, der nur von der Datei abhängt, auf die der Name zeigt: Der Hash eines Chunks ändert sich, sobald sich ein Chunk ändert, den er importiert, und neue Hashes komprimieren etwas anders, sodass eine Änderung an anderer Stelle die Zahl einer Route um bis zu 0,1 kB verschieben würde. Jede Zeile nennt, wie viele Bytes bis zur Obergrenze bleiben oder wie viele darüber liegen. Was die Teile einer Seite von selbst nachladen, steckt nicht in dieser Zahl: Die Suite für das erste Laden zählt für die Seiten in `CODE` (`first-load/pages.ts`) allen Code, der vor dem Inhalt angefragt wird.

## Fehler

Jeder Fehler ist ein Toast; Fehler erscheinen nie im Seiteninhalt.

- Änderungen laufen über `useApiMutation` (`src/auth/mutation.ts`), öffentliche Formulare über `useSubmit` und fehlgeschlagene Ladevorgänge über den Handler des Query-Caches (`src/query.ts`), der „Erneut versuchen“ anbietet.
- Fehler des Gateways tragen die Anfrage-ID.
- Änderungen an Katalogmodellen und Limits senden `If-Match` mit der Revision, auf der sie gemacht wurden. Ein `412` lädt neu, was sich geändert hat, sagt das und schließt den Bearbeitungsdialog.
- Ein fehlendes Objekt (404) ist ein eigener Zustand der Seite oder des Sheets.
- Eine beendete Sitzung führt zur Anmeldung und danach zurück, ob eine Änderung, ein Ladevorgang oder die Sitzungsprüfung sie bemerkt (`src/auth/session-end.ts`).
- Ein Ladevorgang, der scheitert, weil das Gateway oder die Anfrageprotokolle nicht verfügbar sind, bekommt keine eigene Toast-Meldung. Die Übersichten zeigen die Meldung des Gateways an der Stelle ihrer Kacheln.
