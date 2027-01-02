---
title: Console
description: How the web console reads data, checks rights, loads its code and shows errors.
order: 2
---

The console is a static React app in `apps/console`, served on the gateway's domain. Its session cookie is therefore first-party and it needs no CORS; only web apps that call the model API from a browser need their origins in `KAESO_CORS_ALLOWED_ORIGINS`. The console keeps nothing but the HttpOnly cookie the gateway sets. Lists, filters, periods and open details live in the address, so links can be shared and the back button works.

| Part | Where |
| --- | --- |
| Routes, loaders and pages | `src/routes`, `src/features` |
| The Platform API client, typed from `openapi.json`, and its queries | `src/api` |
| Session, rights and route guards | `src/auth` |
| The app frame, sidebar, command palette and shortcuts | `src/shell` |
| Console-only compositions of library parts | `src/kaeso` |
| The languages and their catalogs | `src/i18n` |
| Money, periods, labels and other values as the console writes them | `src/format` |
| Generators, the stacks, sample data, the translation check, budgets and licenses | `scripts` |
| The lint rules for layout-only classes and translated text | `eslint` |
| The end-to-end suite | `e2e` |
| The development stack's mock provider, identity provider, releases and master key | `stack` |

## Rules

- **Only the Platform API**, and every call through the client in `src/api`. Nothing the API can't do is shown, and nothing is faked.
- **The gateway may be of an earlier release.** An update switches the console first, so until the new gateway is healthy, up to 10 minutes later, the old one answers the new console. A page therefore stands an answer without a field this release adds, and an endpoint that isn't there yet: it leaves the part out or falls back to what it showed before. The types from `openapi.json` say that such a field is always there, so nothing else points to it. Keep the fallback for three releases: the Release workflow opens the console's pages with the gateways of the last three ([gateways side by side](updates.md#gateways-side-by-side)).
- **Rights come from the API, never guessed.** Organization rights come from `auth/session`, project rights from `GET …/projects/{project}/my-rights`, and each right's name, description, category and needs from `GET orgs/{org}/rights`. A `403` is final: an area a person can't see is hidden, and so is every action they have no right to. A setting they can read but not change stays visible and locked, with the right's name and who can give it (`useNeedsRight`). **View as** shows an administrator the console with another member's or a role's rights; the client refuses every change while it is on.
- **Providers come from the API too.** Each provider's name, key page, key prefix and formats come from `GET orgs/{org}/providers`, which the organization's route loads once and keeps for an hour. The console names no provider in its code, so a provider the gateway adds appears without a new console. An id the gateway no longer lists, such as in old logs, shows as the id with a capital first letter.
- **No secrets in the browser.** The console never reads the session cookie, and it shows key secrets once and never stores them. `localStorage` holds only the last organization and project, the last page of each area of the sidebar, the projects opened last and how many rows its projects took, recently opened items, the ids of pinned projects, the theme, the language, the sidebar's width and state, the request log's columns and density, the playground's unsent prompts, the release whose banner was closed, whether one stood over the Overview and the id of the account that uses this browser. `sessionStorage` holds an invitation's token, an agent's request for access, a device's code or a Kaeso app's sign-in, with the email address typed there, only while the person signs in to answer it, and how far the pages left last were scrolled. Other tokens from links, and the secrets a mutation returns, stay in memory and are dropped once used or once their dialog closes.
- **Dialogs open fresh.** Everything a dialog keeps lives in a component that mounts anew on every open: inside a `DialogScope`, or rendered only while the dialog is open. That includes fields, the step, a result or a secret shown once. A sheet for one row never shows another row's data.
- **Tokens in links travel in the fragment.** The console reads `location.hash` once, calls the API, and replaces the address without it.
- **Every visible element comes from `@logicplanes/kaeso-ui`**, and `className` holds layout only: margin, width, grid, flex, gap and position. `pnpm lint` enforces it with the rules in `apps/console/eslint/kaeso.js`.
- **Every word in three languages**, through `t()` ([translations](../translations.md#the-console)).
- **Descriptions are one sentence that fits on one line.** The limit depends on the place. A settings row allows 60 characters (50 beside an input), and a section or page 80 (70 beside actions). A dialog allows 100, an empty state 90 and a toast 60. `src/copy.test.ts` checks rows, sections, pages, dialogs, dialog steps and empty states in every language, German and Chinese with 15% slack, and `src/toast-copy.test.ts` checks toasts the same way.

## Data

Every read is a TanStack Query query keyed by the request, and every change is a mutation that invalidates what it touches and the audit log.

- **The client** in `src/api/client.ts` is `openapi-fetch` with the types that `pnpm --filter kaeso-console generate` writes from `openapi.json` into `src/api/generated`. The console's `dev`, `build`, `typecheck`, `test` and `e2e` scripts run the generator first, and its output is never committed. The client sends the session cookie and turns every failure into an `ApiError` with the API's `type`, `message`, `param` and the `kaeso-request-id` (`src/api/errors.ts`).
- **Lists** use cursor paging (`src/api/paging.ts`), and **exports** are streamed downloads (`src/api/download.ts`).
- **Search parameters.** Each route checks its search in one function that `validateSearch` and the page's `Route.useSearch({ select })` share. A value a page doesn't know falls back to its default.
- **Freshness** (`src/query.ts`). Cached data shows at once and refetches in the background. How long an answer stays fresh depends on what changes it (`src/api/fresh.ts`): usage, request and audit logs, spend and last use change as requests arrive and stay fresh for a minute; everything else changes only when someone changes it and stays fresh for five minutes, unless its query sets a time of its own, as the organization, its projects, models and provider keys do with a minute. A change made in the console reloads what it touches at once. A page opened again, by a link or by Back, shows its data at once and asks again only for what is older than that. The session is fresh for a minute and is checked again on focus and every minute. A long list refreshes on focus only while one page of it is loaded, so coming back to the window never reloads every page someone scrolled through. A change reloads only what it touches: the organization itself is keyed `["orgs", org, "view"]`, so reloading it leaves the lists inside the organization alone. Changes and client errors are never retried; other failed reads are retried twice.

## Styling

The console has no styles of its own, except for the outline of a page that `index.html` shows until the first page is drawn: an overview's board, a list's rows and what stands above them, or the name alone, the same as `src/shell/page-pending.tsx` draws for a page that takes longer. `@logicplanes/kaeso-ui` provides every visible element and the stylesheet, and console code uses Tailwind only for layout, from the same token scale. A Vite plugin serves two pre-paint scripts as one file, `theme-init.js`: the library's, which sets the theme, and the console's `src/boot.js`, which marks that outline and asks at once who is signed in and for the data the page's address already names. Usage is asked for only once an answer has named the right to it. When a page's first question changes, it changes in `src/boot.js` too; `first-load/early.spec.ts` fails when one goes out twice or for nothing. `src/api/early.ts` hands each of those answers to the console once, and throws them away when the session ends. Both scripts come as a file, so the content security policy allows no inline script. The policy also requires Trusted Types for scripts and allows no Trusted Types policy, so no code can turn a string into HTML or a script, nor make a policy that would. The end-to-end suite's dev server reads these two rules from the image's `Caddyfile` and sends them too.

## Bundles

The router splits routes (`autoCodeSplitting`), so a page's code loads with the page. The build rewrites imports from `@logicplanes/kaeso-ui` to the library's per-component entry points, and each `icons.name` to that icon's own import (`uiEntryImports` in `vite.config.ts`). A page then carries only the components and icons it draws. What is closed when a page opens, a dialog, the content of a sheet or a hidden tab, isn't imported by the page: `onPress` and `onTab` in `src/shell` load it with the first press. `Reach` around the button or list fetches it before that: quietly once the page has nothing left to load, or as soon as a pointer, a finger or the focus is there.

What the first paint doesn't need loads when it is used:

- The toaster
- The command palette
- The recent sign-in dialog
- The shortcuts list
- "Create organization"
- The sidebar's menus
- Tooltips
- The date picker's calendar
- The search list behind a filter or a model button

The sidebar's menus and the search lists load as soon as the page has its answers, the notices and the calendar once it is idle, and all of them when somebody touches it (`src/shell/still.ts`), so the first press opens them at once. After them come the pages somebody is likely to open next, one after the other and by the person's rights (`src/shell/next-pages.tsx`), but not on a device that saves data or on a 2G line. The board of the overviews and of Analytics, and the sign-in steps after the email address, load alongside the data they wait for. A page starts its data in its route's loader, which the router runs as soon as someone points at, focuses or touches a link to it, so the data is usually there when the page opens. A loader asks only for what the page itself asks for with the person's rights, and doesn't wait for it, so it never holds up the change of page. The request logs and audit logs read their filters in a module of their own (`src/api/queries/route-prefetch.ts`) that only those routes load, and analytics works out what to ask for in `src/kaeso/analytics/ask.ts`, as the page itself does. The account, organization and instance settings each start their pages' data in their layout's loader (`src/api/queries/settings-prefetch.ts`), and the settings sidebar starts it as soon as a pointer or finger reaches a link.

`pnpm build` fails when a route's first paint grows past its ceiling in `scripts/budget.mjs`, or when page code from `src/features` reaches the entry. To get back under it:

- Import only types from a page into its route file. The route tree is in the entry, so a value import pulls the page into every page.
- Give code that the entry imports, but that later pages use, a module of its own.
- Load what the first paint doesn't draw when it is used, or when the page is idle.
- Put such a part into `Late` (`src/shell/late.tsx`) instead of React's `Suspense`. In a tab from before an update its file is gone; `Late` then leaves only the part's place and offers to reload, where the error would take the page or the whole console with it.
- A route's own files load through `src/shell/route-file.ts`, which the build puts in place of the router's `lazyRouteComponent`. The router reloads the console for a file that can't be loaded. WebKit also cancels files when someone leaves the page, so each is asked for twice, and a file that is still on the server delays the reload by five seconds. The parts of an overview that load after it (`lazy-ready.tsx`) and the frame's listeners are asked for twice for the same reason.

German and Chinese texts load by route the same way: the entry holds none, a language's first texts load before the first paint, and each route brings the texts its code can show ([catalogs by route](../translations.md#catalogs-by-route)).

The check counts the gzipped JavaScript a route loads first, in English and, with the texts they load first, in German and Chinese. It measures each content hash in a file name as a stand-in of the same length that depends only on the file the name points to: a chunk's hash changes whenever a chunk it imports changes, and new hashes gzip a little differently, so a change elsewhere would move a route's number by up to 0.1 kB. Each line says how many bytes are left under the ceiling, or how many over it. What a page's parts ask for by themselves isn't in that number: the first-load suite counts all code asked for before the content of the pages in `CODE` (`first-load/pages.ts`).

## Errors

Every error is a toast; nothing shows an error in the page.

- Changes go through `useApiMutation` (`src/auth/mutation.ts`), public forms through `useSubmit`, and failed loads through the query cache's handler (`src/query.ts`), which offers "Try again".
- Gateway failures carry the request id.
- Edits to catalogue models and limits send `If-Match` with the revision they were made on. A `412` reloads what changed, says so, and closes the edit's dialog.
- A missing object (404) is the page's or sheet's own state.
- An ended session goes to sign-in and back, whether a change, a load or the session check finds it (`src/auth/session-end.ts`).
- A load that fails because the gateway or the request logs are unavailable gets no toast of its own. The overviews say the gateway's message in the place of their board.
