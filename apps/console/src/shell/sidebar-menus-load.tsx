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

/**
 * Opens a menu that was pressed before its code was there as soon as it is. A press still going on by then opens it at its end,
 * like any other: opened before, the same press's click would close it again.
 */
export function OpensWhenReady({ ready, children }: { ready: boolean; children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  const held = useRef<"down" | "over">(undefined);
  const open = () => {
    held.current = undefined;
    box.current?.querySelector("button")?.click();
  };
  useEffect(() => {
    // The library's own code may have come in the same draw: then the button gets what answers a press only after this effect.
    if (ready && held.current === "over") queueMicrotask(open);
  }, [ready]);
  const hold = (e: SyntheticEvent, press: "down" | "over") => {
    e.preventDefault();
    e.stopPropagation();
    held.current = press;
  };
  const down = (e: SyntheticEvent) => {
    // A new press belongs to the button, whatever became of the one before.
    if (e.type === "pointerdown") held.current = undefined;
    if (!ready || held.current === "down") hold(e, "down");
  };
  const click = (e: SyntheticEvent) => {
    if (ready && held.current !== "down") return;
    hold(e, "over");
    if (ready) open();
  };
  const key = (e: SyntheticEvent & { key: string }) => {
    if (!ready && OPENING_KEYS.has(e.key)) hold(e, "over");
  };
  return (
    <div ref={box} className="contents" onPointerDownCapture={down} onMouseDownCapture={down} onClickCapture={click} onKeyDownCapture={key}>
      {children}
    </div>
  );
}
