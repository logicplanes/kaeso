---
title: Dokumentations-Website
description: Wie der Build aus den Markdown-Seiten docs.kaeso.app macht, für Änderungen an apps/docs.
order: 3
---

Die Dokumentation ist das Paket `kaeso-docs` in `apps/docs`: Markdown-Seiten, beim Build zu einer statischen Website kompiliert, die nur mit `@logicplanes/kaeso-ui` gezeichnet wird. [Dokumentation schreiben](../documentation.md) behandelt die Seiten; diese Seite behandelt den Code, der daraus die Website macht.

```mermaid
flowchart TD
  accTitle: Von Markdown zur Website
  accDescr: Beim Build liest scripts/content die Seiten in content und die gezeichneten Diagramme in diagrams, prüft sie und schreibt virtuelle Module für die Website jeder Sprache, jede Seite und die Suche. Die React-App in src zeichnet sie mit der UI-Bibliothek, und Vite schreibt dist.
  subgraph build [Beim Build, in Vite]
    pages[content/<br>die Seiten] --> compiler
    diagrams[diagrams/<br>die gezeichneten Diagramme] --> compiler
    compiler[scripts/content<br>prüft Frontmatter, Links,<br>Anker und Bilder]:::accent --> modules[Virtuelle Module<br>Website, Seiten und Suche<br>für jede Sprache]
  end
  modules --> app[src/<br>React und kaeso-ui] --> dist[dist/<br>die statische Website]
```

## Der Build

`apps/docs/scripts/content` macht aus den Seiten die Module der Website:

| Datei | Aufgabe |
| --- | --- |
| `frontmatter.ts` | Die vier Felder der Frontmatter, mit einer Meldung für jeden Fehler |
| `slug.ts` | Die Überschriften-Anker von GitHub und die Adressen aus Dateinamen |
| `compile.ts` | Eine Seite: der Lexer von marked mit abgeschaltetem Roh-HTML, dann das Seitenformat aus `src/markdown/ast.ts`, mit geprüften Links, Code-Gruppen aus aufeinanderfolgenden Fences mit `tab`, Link-Karten aus Listen von Seitenlinks und dem Text jedes Abschnitts für die Suche |
| `site.ts` | Eine Sprache: Adressen, die Seitenleiste, die Seiten in Lesereihenfolge, relative Links so aufgelöst wie auf GitHub, Bilder und ihre Größen |
| `docs.ts` | Alle Sprachen und die Prüfung, dass sie dieselben Seiten in derselben Reihenfolge enthalten |
| `diagram.ts`, `mermaid.ts`, `diagrams.ts` | Die Diagramme: ihre Mermaid-Konfiguration aus den Tokens von Kaeso, ihr Zeichnen in Headless-Chromium und `pnpm --filter kaeso-docs diagrams` |
| `agents.ts` | Eine Seite als Markdown mit Links auf das Markdown der anderen Seiten, und `llms.txt` |
| `plugin.ts` | Das Vite-Plugin: virtuelle Module, Neuladen in der Entwicklung, eine HTML-Datei pro Seite und Sprache, die `404.html`-Dateien und die Sitemap |
| `github.ts` | Die Zahl der Sterne von logicplanes/kaeso aus der API von GitHub, einmal pro Build gelesen, mit `GITHUB_TOKEN`, wenn es gesetzt ist; die Seitenleiste zeigt sie ab 100 neben **Stern auf GitHub**, und ein Build, der GitHub nicht erreicht, zeigt keine |
| `check.ts` | `pnpm --filter kaeso-docs check:content`: dieselben Prüfungen, ohne die App zu bauen |

In der Entwicklung wird ein Problem ausgegeben, und die Seite wird trotzdem gezeichnet. Der Build und `check:content` schlagen daran fehl und nennen die Datei.

## Sicherheit

Jeder kann eine Seite im Browser auf GitHub vorschlagen, daher behandelt der Build Seiten als nicht vertrauenswürdigen Text:

- marked zerlegt nur in Tokens, mit abgeschalteten HTML-Tokenizern, sodass `<script>`, `<img onerror>` und jedes andere Tag wörtlicher Text bleiben.
- Link-Referenzen sind abgeschaltet, und Links behalten nur http, https und mailto. Das Schema wird geprüft, nachdem Leerraum und Steuerzeichen entfernt sind, sodass `java\nscript:` auffällt.
- Bilder kommen nur aus `content/`.
- Der Browser erhält einfache Objekte, nie HTML, und nichts setzt `innerHTML`.

`scripts/content/compile.test.ts` enthält die Fälle.

## Diagramme

Ein `mermaid`-Block wird beim Build zu zwei statischen SVG-Dateien, sodass kein Mermaid-Code den Browser erreicht und die strenge Content Security Policy bestehen bleibt. `mermaid.ts` zeichnet jedes Diagramm in Chromium mit den Farben, der Schrift und dem Radius von `@logicplanes/kaeso-tokens`, einmal hell und einmal dunkel. Dann schreibt es jeden berechneten Stil auf sein Element und entfernt das Stylesheet, sodass ein mit `<img>` gezeigtes SVG nichts von der Seite braucht.

Die Zeichnungen sind in `apps/docs/diagrams/` committet, benannt nach einem Hash aus Quelltext des Diagramms, Mermaid-Version und Konfiguration. Ein Build ohne Chromium liest sie nur. Die Seite zeigt beide mit `ThemeImage`, und die zum aktuellen Theme passende ist sichtbar.

## Tabellen und Einträge

`src/markdown/render.tsx` entscheidet, wie sich eine Tabelle liest, damit Autoren einfache Markdown-Tabellen schreiben:

- Eine Tabelle mit drei oder mehr Spalten, deren Zeilen Fließtext tragen, wird bei jeder Breite zu einer Liste von Einträgen. Fließtext heißt: eine Spalte nach der ersten mit durchschnittlich mehr als etwa 40 Zeichen oder einer Zelle über 90; ein chinesisches Zeichen zählt doppelt.
- In einem Eintrag ist die erste Zelle der Name, in Mono, wenn sie nur Code enthält. Überwiegend kurze Spalten stehen als Angaben daneben, der Rest ist darunter seine Beschreibung.
- Andere Tabellen mit drei oder mehr Spalten bleiben ab 640 Pixel Breite Tabellen und werden auf Telefonen zu denselben Einträgen.
- Eine `####`-Überschrift aus genau einem Code-Abschnitt beginnt einen Parametereintrag, der genauso gezeichnet wird. Ein Absatz direkt danach, der ` · ` enthält, ist seine Angabenzeile, und der Eintrag reicht bis zur nächsten Überschrift.

## Laden

`src/router.tsx` hat einen Routenbaum pro Sprache. Sein Layout lädt das Website-Modul der Sprache, das die Seitenleiste sowie Adresse und Titel jeder Seite enthält, sodass die Seitenleiste mit dem Rahmen gezeichnet wird und nie springt. Beschreibung und Datei einer Seite stecken in ihrem eigenen Chunk, und **Auf dieser Seite** entsteht aus ihren Überschriften, denn nur eine geöffnete Seite zeigt sie. Das Modul führt die Seiten in Lesereihenfolge, daher sind die vorherige und die nächste Seite ihre Nachbarn dort. Jede Adresse lädt den eigenen Chunk ihrer Seite.

- Fährt jemand mit der Maus über einen Link oder fokussiert ihn, wird der Chunk der Seite geladen (`defaultPreload: "intent"`), sodass sich Seiten sofort öffnen.
- Der Code der Suche lädt kurz nach dem ersten Zeichnen. Ihr Index, der Anfangstext jedes Abschnitts, lädt, sobald jemand auf die Suchschaltfläche zeigt, sie fokussiert oder die Suche öffnet. Was jemand tippt, bevor sie geladen ist, wird zu ihrer Abfrage.
- Die Suche nennt zuerst Seiten, deren Titel jedes Wort enthält, dann Überschriften, dann Abschnitte, deren Text es enthält, und zeigt eine Zeile dieses Textes mit den markierten Wörtern. Ein Plural findet auch den Singular, und findet sie nichts, erlaubt sie einen Tippfehler in einem längeren Wort.
- Das HTML jeder Seite lädt die Chunks ihrer Sprache und der Seite selbst vorab.
- `vite.config.ts` schreibt Importe aus `@logicplanes/kaeso-ui` auf die Einstiegspunkte der einzelnen Komponenten um (`uiEntryImports`), wie in der Konsole.
- Die Website lädt nichts außer ihren eigenen Chunks, die die Loader des Routers behalten, und braucht daher kein TanStack Query.

Der erste Besuch einer englischen Adresse folgt den Sprachen des Browsers und wechselt ohne Navigation nach `/de` oder `/zh-CN`. Eine im Menü oder in der Suche gewählte Sprache wird als `kaeso-docs:locale` gespeichert. Der Tab, den jemand in einer Code-Gruppe wählt, wird als `kaeso-docs:code-tab` gespeichert, und jede Gruppe mit einem Tab dieses Namens öffnet sich auf jeder Seite mit ihm.

## Navigation

Die Seitenleiste öffnet die Gruppe mit der aktuellen Seite und lässt die anderen so, wie die Leserin oder der Leser sie verlassen hat, anfangs geschlossen. Die Unterseiten einer Seite sind unter ihr eingeklappt, mit einem Pfeil daneben, außer Sie sind auf ihr oder einer von ihnen. **Auf dieser Seite** steht ab 1280 Pixel Breite neben dem Text und scrollt selbst, wenn es höher als das Fenster ist. Schmaler ist es unter der Beschreibung der Seite eingeklappt.

## Ausgabe

`pnpm --filter kaeso-docs build` schreibt `apps/docs/dist`: eine HTML-Datei für jede Seite in jeder Sprache, mit ihrem `<head>` für Suchmaschinen und Linkvorschauen. Jede Seite liegt außerdem als Markdown unter ihrer Adresse mit `.md`, und eine `llms.txt` pro Sprache listet diese Dateien für Coding-Agenten und KI-Suche auf. **Seite kopieren** unter der Beschreibung jeder Seite kopiert diese Datei; sein Menü öffnet sie oder bittet ChatGPT oder Claude, sie zu lesen. Daneben liegen eine `404.html` pro Sprache, `sitemap.xml`, `robots.txt` und die [Content Security Policy](../releasing.md#content-security-policy) der Website in `csp.txt` und `_headers`.

Der Build endet mit zwei Prüfungen. `scripts/budget.ts` prüft den Rahmen und jede Seite gegen ihre Bundle-Budgets, und `scripts/check-site.mjs` prüft die Sitemap und den `<head>` jeder Seite. `pnpm --filter kaeso-docs licenses:check` prüft danach die Lizenz jedes Pakets im Build.
