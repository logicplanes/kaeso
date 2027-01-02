# apps/workbench

Every state of Kaeso's own components, to work on them and to test them in a browser. The root [`AGENTS.md`](../../AGENTS.md) holds the setup and the definition of done, [`packages/AGENTS.md`](../../packages/AGENTS.md) the library's design rules. It is never published: people read about the general components at https://taso-ui.com, whose library, tokens and showcase live in https://github.com/logicplanes/taso.

- **One module per component** in `src/demos`: `meta`, `examples`, `kinds`, `conditions` and `States`. `scripts/gen-pages.mjs` makes three pages of it: `/components/<name>` with everything people choose between, `/components/<name>/examples`, and `/components/<name>/states` with every state beside the others, in light and in dark. A state only a pointer or the keyboard brings comes with `data-force`.
- **The agent guide** `packages/ui/ai/component-guides.md` is made from the same modules, so an example is code somebody can copy: it takes its data from `src/fixtures`, and the type check compiles each one by itself.
- **The browser tests** in `e2e` run against the build, in Chromium and where Safari differs in WebKit: accessibility in both themes, type, motion, geometry, focus rings, phone width, even edges, a strict content security policy, and what single components promise. They run on GitHub; locally run the one you work on.
- **A new component** of Kaeso's own gets its module here in the same change. One that knows nothing of Kaeso belongs in Taso.

```bash
pnpm --filter kaeso-workbench dev
pnpm --filter kaeso-workbench build
pnpm --filter kaeso-workbench e2e
```
