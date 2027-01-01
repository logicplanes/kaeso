# AGENTS.md

Rules for working on the UI library: `@logicplanes/kaeso-tokens` in `packages/tokens` and `@logicplanes/kaeso-ui` in `packages/ui`. The root [`AGENTS.md`](../AGENTS.md) holds the setup, the definition of done and the rules for the whole repository; the workbench has its own in [`apps/workbench/AGENTS.md`](../apps/workbench/AGENTS.md).

`packages/ui/AGENTS.md` is a different file: the rules for apps that build interfaces with the library, shipped in the npm package. Follow it too, and change it only when those rules change.

## What the library is

- **Is:** Kaeso's own part of its interface: the frame, the lists and tables, everything that knows what a key, a model or a right is, their words, and the tests that keep them honest.
- **Is built on [Taso](https://taso-ui.com)**, Logicplanes' library of general components, in a repository of its own ([logicplanes/taso](https://github.com/logicplanes/taso)). Both packages pin one exact version of it and pass its parts on under the same names, so the console imports a `Button` and a `List` from the same place. A button, a field, a menu, a chart or a token is changed there, and comes here with Taso's next version.
- **What goes where:** a part is Taso's when it is one single part, knows nothing of a product and is needed by nearly every app. Everything else is Kaeso's. In doubt it stays here.
- **Is not:** an application. The console and the documentation site compose these components from the workspace and never style one of their own; a component or variant only Kaeso needs is added here, in the same pull request.

## Checks

The root definition of done covers the library. `pnpm build` builds both packages, checks the bundle budgets (`packages/ui/scripts/budgets.mjs`) and builds the workbench, whose page generator writes `packages/ui/ai/component-guides.md`; `pnpm release:check` packs both packages and checks the tarballs; `pnpm --filter kaeso-workbench e2e` runs the workbench's Playwright suite against its build. Then look at the changed component's `/components/<slug>/states` page in light and dark, at desktop and phone widths, and where the console shows it in English, German and Chinese, fix what looks wrong, and put the pictures before and after into the pull request ([pictures](../AGENTS.md#pictures)).

## Design rules

1. **Pure white and pure black.** Light mode on `#ffffff`, dark mode on `#000000`; text one step off pure.
2. **Monochrome interface.** Colour only in data, in status marks that sit next to a word or an icon, and in a release's accent beside an announcement's words (`Announcement accent`), never under them. Never colour alone.
3. **Pills** for every single-line control; concentric radii for containers.
4. **Tokens only.** Components use role names (`bg-panel`, `text-fg-secondary`, `h-36`, `rounded-pill`). No hex or rgb literals, no arbitrary Tailwind values or variants, no `dark:`, no `border` on controls (rings are shadows), no length off the scale, no duration off the motion table. `pnpm lint` enforces it (`packages/ui/scripts/lint.mjs`). A finding that applies everywhere changes a token in Taso, or one of Kaeso's own in `packages/tokens/src/tokens.ts`, not a component.
5. **One gutter, boxes on it.** Every box (a control, a selected tab, a row's hover fill, a group) starts and ends on the gutter, 24px in the content panel and 16px below 640px (`px-gutter`); text inside a box sits 12px further in. Nothing bleeds into the gutter through a negative margin. The rule and its exceptions are in `packages/ui/foundations/layout.md`.
6. **Nothing changes size when its state changes.** Labels that change (Copy → Copied, Save → Saving…) reserve every variant's width (`SwapText`, `reserveLabels`). Hover, focus, selection and loading never move a pixel.
7. **Focus rings for the keyboard only.** A clicked control never keeps a ring.
8. **No decorative cards, icons or dots.** Content sits on the panel; empty states, dialogs, badges and status labels carry words. The one icon an empty state may show is its place's own, as in the navigation, small and without a tile above the words of a page or a sheet (`Empty icon`).
9. **Never a serif.** Every control and portal inherits Inter; code uses Geist Mono.
10. **The wordmark alone in interfaces.** `Logo.Wordmark size="nav"`, top left, 28px in and 28px down in the sidebar and on sign-in screens; a sidebar whose app has places to switch between gives that spot to their switcher (`Sidebar.Brand lead`, or the picture at the top of an `AppSidebar`'s rail); on the phone bar it sits on the page's 16px gutter, and on a phone's sign-in screen on the form's 16px gutter; an About page sets it large and dim in the middle (`AboutHeader`). The console leaves it out of its phone bar and sidebar, where the window or the tab already names Kaeso: `wordmark={false}` on `AppFrame` and `Sidebar.Brand` keeps the phone bar's buttons at its end and the sidebar's first row to its switcher, and `AppFrame`'s `phoneLead` puts that same switcher at the phone bar's left, on the gutter with its avatar 12px in; its sign-in screens and the documentation sites keep it. The mark is for favicons, app icons and avatars; the lockup for artwork outside interfaces.
11. **Every component:** `forwardRef` with a `displayName`; `KAESO_<NAME>_VARIANTS` (classes and a description per key) and `KAESO_<NAME>_DEFAULT_VARIANTS`; optional props typed `?: T | undefined`; an accessible name required where there is no visible label; forced states through `data-force` for the `/states` pages.
12. **Every component is described in data.** Each component folder has a `docs.ts` with the component's description and one sentence per prop, written so someone knows when to pass it; an empty string uses Taso's shared description. The registry and the agent guides are generated from it, and the build fails when a description is missing.
13. **Overlays portal into the nearest `PortalContainer`** (themed regions, previews, persisted islands) and position against the window, so a popup flips, shifts and scrolls inside the viewport at any zoom.
14. **Copy follows the voice:** sentence case, a verb first on buttons, no exclamation points or emoji, errors that say what to do next. Examples use realistic Kaeso data, never lorem ipsum, and describe the console in Kaeso's own terms.
15. **Every word in three languages.** Library text lives beside its key (`t("dialog.close", "Close")`) with German and Simplified Chinese in `packages/ui/src/i18n/locales`; the words of Taso's components come with Taso. Tests check that every key exists in all three.
16. **No setup checklists.** The library has no setup checklist or numbered steps component and never gets one back. A new project shows its normal screens with their `Empty` states; a task in several steps is a `StepDialog`.
17. **Coverage thresholds** live in each package's `vitest.config.ts`.
18. **Versions:** both packages always share Kaeso's version, whatever Taso's is. A change to how a component looks that keeps its API is minor; an API change is major.

## Where things are

| Path                                                | Holds                                                                                              |
| --------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `packages/tokens/src/tokens.ts`                     | The role tokens only Kaeso has; the others come from `@logicplanes/taso-tokens`                    |
| `packages/ui/src/components/<name>/`                | One folder per entry point: Kaeso's component with its `docs.ts` and tests, or Taso's, passed on   |
| `packages/ui/src/i18n/`                             | `LocaleProvider` with Taso's words and Kaeso's, and Kaeso's English, German and Chinese catalogues |
| `packages/ui/src/styles/kaeso.css`                  | The variants and utilities only Kaeso's own components use; the others are in Taso's `taso.css`    |
| `packages/ui/AGENTS.md`, `packages/ui/foundations/` | The rules for apps that use the library, shipped in the package                                    |
| `packages/ui/ai/`                                   | Generated by the build: component registry, guides, `tokens.md`, `icons.md`; never edit            |
| `packages/ui/scripts/`                              | The build steps, the bundle budgets and the token lint                                             |
| `scripts/check-pack.mjs`, `scripts/licenses.mjs`    | The package checks and the licence check of both packages' dependencies                            |
