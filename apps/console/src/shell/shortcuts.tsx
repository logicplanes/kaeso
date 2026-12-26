import { useEffect, useRef, useState } from "react";
import { useNavigate } from "@tanstack/react-router";
import { areaKeys, type Area } from "./areas";
import { useCreateAction } from "./create-action";
import { takeEarlyKeys } from "./early-keys";
import { useGoKeys } from "./go-keys";
import { isPaletteOpen } from "./palette-store";
import { onShortcutSheet, openShortcutSheet } from "./shortcuts-store";
import { Late } from "~/shell/late";
import { lazyReady } from "./lazy-ready";

const AREA_OF: Record<string, Area | undefined> = { Digit1: "home", Digit2: "project", Digit3: "settings" };

function typing(target: EventTarget | null): boolean {
  return target instanceof Element && !!target.closest("input, textarea, select, [contenteditable=true], [role=combobox]");
}

// A notice is a dialog by its role too, but it lies beside the page and not on it.
function layerOpen(): boolean {
  return !!document.querySelector("[role=dialog]:not(.k-toast), [role=menu], [role=listbox]");
}

export function ShortcutsHost() {
  const navigate = useNavigate();
  const create = useCreateAction();
  const goKeys = useGoKeys();
  const pendingG = useRef<number>(0);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const area = areaKeys() && e.altKey && !e.metaKey && !e.ctrlKey && !e.shiftKey && AREA_OF[e.code];
      const tile = area && !typing(e.target) && !layerOpen() && document.querySelector<HTMLElement>(`[data-sidebar-rail] [data-area=${area}]`);
      if (tile) {
        e.preventDefault();
        // Held down it would go on hiding and showing.
        if (e.repeat) return;
        const inRail = document.activeElement?.closest("[data-sidebar-rail]");
        tile.click();
        // The focus goes along, so its ring never marks the area people have left.
        if (inRail) requestAnimationFrame(() => tile.focus());
        return;
      }
      if (e.metaKey || e.ctrlKey || e.altKey || typing(e.target) || layerOpen() || isPaletteOpen()) return;
      if (Date.now() - pendingG.current < 1200) {
        pendingG.current = 0;
        const go = goKeys.find((k) => k.key === e.key);
        if (go) {
          e.preventDefault();
          void navigate({ to: go.to });
        }
        return;
      }
      switch (e.key) {
        case "g":
          pendingG.current = Date.now();
          return;
        case "c":
          if (create && !create.disabledReason) {
            e.preventDefault();
            create.run();
          }
          return;
        case "/": {
          const search = document.querySelector<HTMLInputElement>("main input[type=search], [data-page-search] input");
          if (search) {
            e.preventDefault();
            search.focus();
          }
          return;
        }
        case "?":
          e.preventDefault();
          openShortcutSheet();
          return;
      }
    };
    window.addEventListener("keydown", onKey);
    for (const e of takeEarlyKeys()) onKey(e);
    return () => window.removeEventListener("keydown", onKey);
  }, [create, goKeys, navigate]);

  return <ShortcutSheetHost />;
}

const ShortcutSheet = lazyReady(() => import("./late-windows").then(async (late) => (await late.shortcutSheet()).default));

function ShortcutSheetHost() {
  const [open, setOpen] = useState(false);
  const [loaded, setLoaded] = useState(false);
  useEffect(
    () =>
      onShortcutSheet(() => {
        setLoaded(true);
        setOpen(true);
      }),
    [],
  );
  if (!loaded) return null;
  return (
    <Late asked={open} onFail={() => setOpen(false)}>
      <ShortcutSheet open={open} onOpenChange={setOpen} />
    </Late>
  );
}
