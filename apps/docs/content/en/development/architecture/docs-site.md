---
title: Documentation site
description: How the build turns the Markdown pages into docs.kaeso.app, for changes to apps/docs.
order: 3
---

The documentation is the `kaeso-docs` package in `apps/docs`: Markdown pages, compiled at build time into a static site drawn only with `@logicplanes/kaeso-ui`. [Writing documentation](../documentation.md) covers the pages; this page covers the code that turns them into the site.

```mermaid
flowchart TD
  accTitle: From Markdown to the site
  accDescr: At build time, scripts/content reads the pages in content and the drawn diagrams in diagrams, checks them and writes virtual modules for each language's site, each page and the search. The React app in src draws them with the UI library, and Vite writes dist.
  subgraph build [At build time, in Vite]
    pages[content/<br>the pages] --> compiler
    diagrams[diagrams/<br>the drawn diagrams] --> compiler
    compiler[scripts/content<br>checks frontmatter, links,<br>anchors and images]:::accent --> modules[Virtual modules<br>site, pages and search<br>for every language]
  end
  modules --> app[src/<br>React and kaeso-ui] --> dist[dist/<br>the static site]
```

## The build

`apps/docs/scripts/content` turns the pages into the site's modules:

| File                                      | Job                                                                                                                                                                                                                                                    |
| ----------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `frontmatter.ts`                          | The four frontmatter fields, with a message for each mistake                                                                                                                                                                                           |
| `slug.ts`                                 | GitHub's heading anchors and the addresses made from file names                                                                                                                                                                                        |
| `compile.ts`                              | One page: marked's lexer with raw HTML off, then the page format of `src/markdown/ast.ts`, with links checked, code groups made from consecutive fences with a `tab`, link cards made from lists of page links, and each section's text for the search |
| `site.ts`                                 | One language: addresses, the sidebar, the pages in reading order, relative links resolved as GitHub resolves them, images and their sizes                                                                                                              |
| `docs.ts`                                 | Every language, and the check that they hold the same pages in the same order                                                                                                                                                                          |
| `diagram.ts`, `mermaid.ts`, `diagrams.ts` | The diagrams: their Mermaid configuration from Kaeso's tokens, their drawing in headless Chromium, and `pnpm --filter kaeso-docs diagrams`                                                                                                             |
| `agents.ts`                               | A page as Markdown with links to the other pages' Markdown, and `llms.txt`                                                                                                                                                                             |
| `plugin.ts`                               | The Vite plugin: virtual modules, reloads in development, an HTML file per page and language, the `404.html` files and the sitemap                                                                                                                     |
| `prerender.ts`                            | Writes every page, rendered by `src/entry-server.tsx`, into its HTML file, and the library's inline styles into a stylesheet                                                                                                                           |
| `github.ts`                               | The star count of logicplanes/kaeso from GitHub's API, read once a build with `GITHUB_TOKEN` when it is set; the sidebar shows it beside **Star on GitHub** from 100 on, and a build that can't reach GitHub shows none                                |
| `check.ts`                                | `pnpm --filter kaeso-docs check:content`: the same checks without building the app                                                                                                                                                                     |

In development, a problem is printed and the page still renders. The build and `check:content` fail on it, naming the file.

## Safety

Anyone can propose a page from a browser on GitHub, so the build treats pages as untrusted text:

- marked only tokenizes, with its HTML tokenizers off, so `<script>`, `<img onerror>` and every other tag stay literal text.
- Link references are off, and links keep only http, https and mailto. The scheme is checked after whitespace and control characters are removed, so `java\nscript:` is caught.
- Images come only from `content/`.
- React draws the pages from plain objects, at build time and in the browser, and nothing sets `innerHTML`.

`scripts/content/compile.test.ts` holds the cases.

## Diagrams

A `mermaid` block becomes two static SVG files at build time, so no Mermaid code reaches the browser and the strict content security policy holds. `mermaid.ts` draws each diagram in Chromium with the colours, type and radius of `@logicplanes/kaeso-tokens`, once light and once dark. It then writes every computed style onto its element and drops the stylesheet, so an SVG shown with `<img>` needs nothing from the page.

The drawings are committed in `apps/docs/diagrams/`, named by a hash of the diagram's source, the Mermaid version and the configuration. A build without Chromium only reads them. The page shows both with `ThemeImage`, and the one for the current theme is displayed.

## Tables and entries

`src/markdown/render.tsx` decides how a table reads, so authors write plain Markdown tables:

- A table of three or more columns whose rows carry prose becomes a list of entries at every width. Prose means a column after the first that averages over about 40 characters, or has a cell over 90; a Chinese character counts as two.
- In an entry, the first cell is the name, in mono when it holds only code. Mostly short columns stand beside it as facts, and the rest is its description below.
- Other tables of three or more columns stay tables from 640 pixels wide and become the same entries on phones.
- A `####` heading that is one code span starts a parameter entry, drawn the same way. A paragraph right after it that holds `·` is its meta line, and the entry runs to the next heading.

## Loading

`src/router.tsx` has one route tree per language. Its layout loads the language's site module, which holds the sidebar and every page's address and title, so the sidebar paints with the frame and never shifts. A page's description and file travel in its own chunk, and **On this page** is made from its headings, because only an open page shows them. The module lists the pages in reading order, so a page's previous and next are its neighbours there. Every address loads its page's own chunk.

- Hovering or focusing a link loads the page's chunk (`defaultPreload: "intent"`), so pages open at once.
- The search's code loads a moment after the first paint. Its index, the opening text of every section, loads when someone points at or focuses the search button, or opens the search. What someone types before it has loaded becomes its query.
- The search looks for the words as they were typed first: pages by their title or description, then headings, then sections by their text, and shows a line of that text with the words marked. Pages that call the same thing by another word (`src/shell/search-words.ts`) stand under **Related** after them, or take their place when no page has the typed words. In every group the guides come before the pages under Development. A plural also finds its singular, and with nothing found the search allows one typo in a longer word.
- Every page's HTML preloads the chunks of its language and of the page itself.
- `vite.config.ts` rewrites imports from `@logicplanes/kaeso-ui` to the library's per-component entries (`uiEntryImports`), as the console's does.
- The site fetches nothing but its own chunks, which the router's loaders keep, so it needs no TanStack Query.

On an English address, `head.js` follows the remembered language, or else the browser's languages, and opens the `/de` or `/zh-CN` page before the English one paints. A language chosen in the menu or the search is remembered as `kaeso-docs:locale`. The tab a reader chooses in a code group is remembered as `kaeso-docs:code-tab`, and every group with a tab of that name opens on it, on every page.

## Navigation

The sidebar opens the group that holds the page you're on and keeps the others as the reader left them, closed at first. A page's sub-pages fold under it, with a chevron beside it, unless you're on it or one of them. A page chosen in the sidebar moves nothing in it: the group you leave stays open until you come to a page from elsewhere, which then stands in sight. Going back leads to where you had been reading (`src/places.ts`). **On this page** stands beside the text from 1280 pixels wide and scrolls by itself when it is taller than the window. Narrower, it folds under the page's description.

## Rendered pages

The build renders every page into its HTML, so readers, search engines and link previews get the page's text, headings, links and tables without running a script. `vite build` builds the app twice: for the browser, and `src/entry-server.tsx` for Node. `prerender.ts` renders each page with a memory history and React's `prerender`, the three not-found pages included, and writes it into the page's HTML file.

- The browser takes the markup over with `hydrateRoot`, so its first render must match it. Anything read from `localStorage` or the window, such as a code group's tab or the sidebar's groups, starts at its default and changes after that, so a reader who collapsed the sidebar or chose another tab sees it change once. `head.js` sets the theme before the first paint and scrolls the sidebar and the page to their places in the first frame that has them.
- The content security policy allows no style attribute, and the library sets a few, such as the sidebar's width. The build moves each into a `data-prerender-style` attribute that a generated stylesheet matches, and the browser makes them inline styles again before it hydrates.
- A not-found page answers every unknown address, so the browser draws it anew. A page whose code can't load, such as a cached page from an older release, stays the page the build wrote.
- Every page's head holds JSON-LD: a language's home page a `WebSite`, every other page a `TechArticle` and a `BreadcrumbList`.

## Output

`pnpm --filter kaeso-docs build` writes `apps/docs/dist`: an HTML file for every page in every language, with the page rendered into it and its head for search engines and link previews. Each page is also written as Markdown at its address with `.md`, and an `llms.txt` per language lists those files for coding agents and AI search. **Copy page**, under every page's description, copies that file; its menu opens it, or asks ChatGPT or Claude to read it. Next to them are a `404.html` per language, `sitemap.xml`, `robots.txt` and the site's [content security policy](../releasing.md#content-security-policy) in `csp.txt` and `_headers`.

The build ends with two checks. `scripts/budget.ts` checks the frame and every page against their bundle budgets, and `scripts/check-site.mjs` checks the sitemap, with a `<lastmod>` for every page, and every page's head. `pnpm --filter kaeso-docs licenses:check` then checks the license of every package in the build.

### Dates

`apps/docs/lastmod.json` holds, for every page, a hash of its Markdown and the day of the release that brought this text. The production build runs from a release tag without history, so it can't ask git.

- Only a release writes the file. The site goes live only with a release, so the Release workflow's **Prepare** job gives the release's day to every page whose Markdown changed since the last one, whichever pull requests changed it. A prerelease dates nothing.
- A pull request never changes the file, so two pull requests that change pages never conflict in it.
- The sitemap's `<lastmod>` and the `TechArticle`'s `dateModified` are that day. A build between releases gives a page that changed since the last one the day of the build.
- A page's Markdown says `\{{version}}`, not the version, so a release alone dates no page.
- The fixture pages have a file of their own in `e2e/fixtures/`, which nothing writes: a fixture page you change gets the day of the build.
- The showcase's `apps/showcase/lastmod.json` works the same way, with a hash of each built page's text.
