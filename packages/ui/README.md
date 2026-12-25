# @logicplanes/kaeso-ui

Kaeso's UI library: React 19 components on Base UI, styled with Tailwind CSS v4 and the Kaeso tokens. Every Kaeso interface is built from it. Its showcase at [ui.kaeso.app](https://ui.kaeso.app) shows every component live, with its props.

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

Every component is also its own import, such as `@logicplanes/kaeso-ui/button`; the charts are under `@logicplanes/kaeso-ui/charts/*`, the parts Kaeso's own interfaces share, such as the rights matrix and the conversation view, under `@logicplanes/kaeso-ui/kaeso/*`, and the helpers under `/format`, `/theme`, `/i18n` and `/utils`.

Installation, theming and every component: [ui.kaeso.app](https://ui.kaeso.app).

## For agents

The package ships its rules in `AGENTS.md`. Load them in your project so every agent follows them: add `@node_modules/@logicplanes/kaeso-ui/AGENTS.md` to your `CLAUDE.md`, or tell agents in your `AGENTS.md` to read `node_modules/@logicplanes/kaeso-ui/AGENTS.md`. The registry of every component and prop is in `@logicplanes/kaeso-ui/ai/component-registry.md` (and `.json`); online as [ui.kaeso.app/components.json](https://ui.kaeso.app/components.json), and with the rules as plain text at [ui.kaeso.app/llms.txt](https://ui.kaeso.app/llms.txt).

## License

MIT. The license covers neither the Kaeso name and logo nor the other companies' marks, which belong to their owners; a provider's logo appears only with its owner's permission, the others are held back while Kaeso clarifies their use, and `brand-assets.json` records the rights to each. Inter and Geist Mono are bundled under the SIL Open Font License 1.1; see `NOTICE.md`.
