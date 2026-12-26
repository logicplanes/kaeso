import type { CommandPalettePending } from "@logicplanes/kaeso-ui";

/** The window that stands in the search's place while its code loads. It comes with the shell's listeners, so the first load does without. */
export const waiting: { Window?: typeof CommandPalettePending } = {};

type Listener = (open: boolean) => void;
const listeners = new Set<Listener>();

export function openPalette(): void {
  for (const l of listeners) l(true);
}

export function onPaletteOpen(listener: Listener): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

let shown = false;

export const isPaletteOpen = () => shown;

export function setPaletteShown(open: boolean): void {
  shown = open;
}
