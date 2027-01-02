# @logicplanes/kaeso-ui

The UI library of the [Kaeso](https://kaeso.app) AI gateway: React 19 components on Base UI, styled with Tailwind CSS v4 and the Kaeso tokens. Every Kaeso interface is built from it.

It is built on [Taso](https://taso-ui.com), Logicplanes' UI library, and passes Taso's general components on under the same names. For an interface of your own take `@logicplanes/taso`: this package is for what shows Kaeso.

## Install

```bash
pnpm add @logicplanes/kaeso-ui react react-dom
```

With Tailwind CSS v4:

```css
@import "tailwindcss";
@import "@logicplanes/kaeso-ui/tailwind.css";
```

Without Tailwind, import the prebuilt stylesheet once: `import "@logicplanes/kaeso-ui/styles.css";` It holds the classes the library itself uses; layout classes of your own need Tailwind or your own styles.

```tsx
import { ThemeProvider, TooltipProvider, Toaster, Button } from "@logicplanes/kaeso-ui";

export function App() {
  return (
    <ThemeProvider>
      <TooltipProvider>
        <Button variant="primary">Create key</Button>
        <Toaster />
      </TooltipProvider>
    </ThemeProvider>
  );
}
```

On a phone (narrower than 640px) menus, selects and popovers come from the foot of the screen. To keep them beside their button, pass `sheetsOnPhone={false}` to `ThemeProvider`.

Every component is also its own import, such as `@logicplanes/kaeso-ui/button`; the charts are under `@logicplanes/kaeso-ui/charts/*`, the parts Kaeso's own interfaces share, such as the rights matrix and the provider picker, under `@logicplanes/kaeso-ui/kaeso/*`, and the helpers under `/format`, `/theme`, `/i18n` and `/utils`.

Theming and every general component: [taso-ui.com](https://taso-ui.com).

Coming from a version before 0.12.0, [`MOVING.md`](https://github.com/logicplanes/kaeso/blob/dev/packages/ui/MOVING.md) lists what left the library and what to write instead.

## For agents

The package ships its rules in `AGENTS.md`. Load them in your project so every agent follows them: add `@node_modules/@logicplanes/kaeso-ui/AGENTS.md` to your `CLAUDE.md`, or tell agents in your `AGENTS.md` to read `node_modules/@logicplanes/kaeso-ui/AGENTS.md`. The registry of every component and prop is in `@logicplanes/kaeso-ui/ai/component-registry.md` (and `.json`).

## License

MIT. The license covers neither the Kaeso name and logo nor the other companies' marks, which belong to their owners; each mark is its owner's own file, shown beside its owner's name to identify the owner's service, and `brand-assets.json` lists every one with its source and conditions. Inter and Geist Mono are bundled under the SIL Open Font License 1.1; see `NOTICE.md`.
