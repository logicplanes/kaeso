import { useCallback, useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { CommandPalettePending } from "@logicplanes/kaeso-ui";
import { later } from "./use-phone";
import { Late } from "~/shell/late";
import { lazyReady } from "./lazy-ready";
import { onPaletteOpen, setPaletteShown } from "./palette-store";

const PaletteUI = lazyReady(() => import("./late-windows").then(async (late) => (await late.palette()).default));
const preload = () => void Promise.allSettled([PaletteUI.preload()]);

const typesIntoPalette = (target: EventTarget | null) => target instanceof Element && target.closest("[data-palette-input]") !== null;

export function CommandPaletteHost() {
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [query, setQuery] = useState("");
  useEffect(() => setPaletteShown(open), [open]);
  const show = useCallback((o: boolean) => {
    if (o) {
      setLoaded(true);
      setQuery("");
    }
    setOpen(o);
  }, []);
  useEffect(() => onPaletteOpen(show), [show]);
  useEffect(() => {
    const t = setTimeout(preload, later());
    return () => clearTimeout(t);
  }, []);
  useEffect(() => {
    // In the field before the next key, which may land there already and would bring only what the field holds.
    const type = (change: (q: string) => string) => flushSync(() => setQuery(change));
    const onKey = (e: KeyboardEvent) => {
      const { key } = e;
      if (e.metaKey || e.ctrlKey) {
        // The code is on its way before the second key of the two is down.
        preload();
        if (key.toLowerCase() !== "k") return;
        show(!open);
      } else if (!open || e.altKey || typesIntoPalette(e.target)) return;
      else if (key.length === 1) type((q) => q + key);
      else if (key === "Backspace") type((q) => q.slice(0, -1));
      // Only its window stands there yet: Enter would press what has the focus behind it.
      else if ((key !== "Escape" && key !== "Enter") || document.querySelector("[data-palette-input]")) return;
      else if (key === "Escape") setOpen(false);
      e.preventDefault();
      e.stopPropagation();
    };
    // Before anything else hears it: the focus may still be in the sidebar, where a letter leads to the row it begins.
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open, show]);
  if (!loaded) return null;
  return (
    <Late asked={open} onFail={() => setOpen(false)} fallback={open && <CommandPalettePending query={query} />}>
      <PaletteUI open={open} onOpenChange={show} query={query} onQueryChange={setQuery} />
    </Late>
  );
}
