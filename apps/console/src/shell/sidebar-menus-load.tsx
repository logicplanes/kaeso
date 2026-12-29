import { useEffect, useReducer, useRef, useState, type ReactNode, type SyntheticEvent } from "react";
import { lazyModule, preload } from "@logicplanes/kaeso-ui/utils";
import { whenDrawn } from "./still";

type Menus = typeof import("./sidebar-menus");

const module = lazyModule<Menus>(() => whenDrawn().then(() => import("./sidebar-menus")), { base: () => import.meta.url });
// Not only once a sidebar asks for it: a phone builds its menu later than somebody may tap for it.
preload(module);

/** The menus' code, and whether it couldn't be loaded; it is asked for again whenever `again` changes, such as with each opening. */
export function useSidebarMenusAgain(again: boolean): { menus: Menus | undefined; failed: boolean } {
  const [, loaded] = useReducer((n: number) => n + 1, 0);
  const [failedFor, setFailedFor] = useState<boolean>();
  const menus = module.current();
  useEffect(() => {
    if (menus) return;
    let live = true;
    // Lost once is often there with the next try, and nobody asks for a menu twice.
    module
      .load()
      .catch(() => module.load())
      .then(
        () => live && loaded(),
        () => live && setFailedFor(again),
      );
    return () => {
      live = false;
    };
  }, [menus, again]);
  return { menus, failed: failedFor === again };
}

export const useSidebarMenus = (): Menus | undefined => useSidebarMenusAgain(false).menus;

const OPENING_KEYS = new Set(["Enter", " ", "ArrowDown", "ArrowUp"]);

export function OpensWhenReady({ ready, children }: { ready: boolean; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const held = useRef(false);
  useEffect(() => {
    if (!ready || !held.current) return;
    held.current = false;
    box.current?.querySelector("button")?.click();
  }, [ready]);
  const hold = (e: SyntheticEvent) => {
    if (ready) return;
    e.preventDefault();
    e.stopPropagation();
    held.current = true;
  };
  const holdKey = (e: SyntheticEvent & { key: string }) => {
    if (OPENING_KEYS.has(e.key)) hold(e);
  };
  return (
    <div ref={box} className="contents" onPointerDownCapture={hold} onMouseDownCapture={hold} onClickCapture={hold} onKeyDownCapture={holdKey}>
      {children}
    </div>
  );
}
