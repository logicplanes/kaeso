import { useCallback, useEffect, useState } from "react";
import { flushSync } from "react-dom";
import { CommandPalettePending } from "@logicplanes/kaeso-ui";
import { later } from "./use-phone";
import { Late } from "~/shell/late";
import { lazyReady } from "./lazy-ready";
import { onPaletteOpen, setPaletteShown } from "./palette-store";

const PaletteUI = lazyReady(() => import("./palette-ui").then((m) => m.default));
const preload = () => void Promise.allSettled([PaletteUI.preload()]);

const typesIntoPalette = (target: EventTarget | null) => target instanceof Element && target.closest("[data-palette-input]") !== null;

export function CommandPaletteHost() {
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [query, setQuery] = useState("");
  useEffect(() => setPaletteShown(open), [open]);
  useEffect(() => {
    if (!open) return;
    // In the field before the next key, which may land there already and would bring only what the field holds.
    const type = (change: (q: string) => string) => flushSync(() => setQuery(change));
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || typesIntoPalette(e.target)) return;
      if (e.key.length === 1) {
        e.preventDefault();
        e.stopPropagation();
        type((q) => q + e.key);
      } else if (e.key === "Backspace") {
        e.preventDefault();
        e.stopPropagation();
        type((q) => q.slice(0, -1));
      } else if ((e.key === "Escape" || e.key === "Enter") && !document.querySelector("[data-palette-input]")) {
        // Only its window stands there yet: Enter would press what has the focus behind it.
        e.preventDefault();
        e.stopPropagation();
        if (e.key === "Escape") setOpen(false);
      }
    };
    // Before anything else hears it: the focus may still be in the sidebar, where a letter leads to the row it begins.
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [open]);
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
    const onKey = (e: KeyboardEvent) => {
      // The code is on its way before the second key of the two is down.
      if (e.key === "Meta" || e.key === "Control") preload();
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        show(!open);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, show]);
  if (!loaded) return null;
  return (
    <Late asked={open} onFail={() => setOpen(false)} fallback={open && <CommandPalettePending query={query} />}>
      <PaletteUI open={open} onOpenChange={show} query={query} onQueryChange={setQuery} />
    </Late>
  );
}
