import { useCallback, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type RefObject } from "react";
import { moveFocus } from "../../utils/move-focus.js";
import { SIDEBAR_MAX, SIDEBAR_MIN, SIDEBAR_WIDTH, clampWidth, useSidebar } from "../sidebar/sidebar-state.js";
import { reducedMotion, slideColumn, slideTiming } from "../sidebar/sidebar-slide.js";
import { useUiText } from "../../i18n/context.js";

// How the sidebar answers people beyond its links and buttons; it loads once the page is idle.

const REST = 120;
// A pointer that goes further than this within the time is on its way somewhere else.
const STILL = 8;
const LEAVE = 160;
// Dragged this far under its smallest width, the panel hides.
const SNAP = SIDEBAR_MIN - 72;
// A menu or list opened from the sidebar stands elsewhere in the page; while one is open, its panel stays.
const OPENED = "[aria-haspopup][aria-expanded=true]";
// A dialog over the page and this panel: a key or a press is for the topmost of them alone.
const COVERED = "[data-backdrop]";

/** Moves the panel and the page from the widths the panel had to the ones it has. */
export function slide(column: HTMLElement, panel: HTMLElement, from: number, to: number, hidden: boolean, width: number) {
  if (!reducedMotion()) slideColumn(column, panel, from, to, hidden, width, "--k-duration-overlay");
}

export interface FeelProps {
  nav: RefObject<HTMLElement | null>;
  panel: RefObject<HTMLElement | null>;
  /** The area the page is in. */
  area: string;
  /** The address of the page on screen. */
  page: string | undefined;
  /** The panel is hidden. */
  hidden: boolean;
  /** Sets the column's width while the edge is dragged; 0 hides the panel. */
  follow: (width: number) => void;
}

export function Feel({ nav, panel, area, page, hidden, follow }: FeelProps) {
  const { peeking } = useSidebar();
  usePeek(nav, area, page, hidden);
  useArrival(panel, hidden && peeking);
  return hidden ? null : <Edge follow={follow} />;
}
Feel.displayName = "AppSidebar.Feel";

// Resting on an area shows its pages in the panel, over the page while the panel is hidden. A pointer that only crosses the
// rail changes nothing, whichever way it goes. Over the page it goes with the page, whatever led to the next one: a row, a list
// or a menu opened from here, the palette, or going back.
function usePeek(nav: RefObject<HTMLElement | null>, current: string, page: string | undefined, hidden: boolean) {
  const { peeking, peekArea, peek, setPeeking, setCollapsed, held } = useSidebar();
  const open = useRef(peeking);
  const stays = useRef(held);
  const shown = useRef<string | undefined>(undefined);
  // An area whose panel was just put away stays quiet until the pointer has left it.
  const quiet = useRef<string | undefined>(undefined);
  const at = useRef(page);
  // Whether the focus was in the panel: what had it there may be gone with the last place's rows.
  const focused = useRef(false);
  const toRail = useCallback(
    (area: string | undefined) => {
      if (focused.current) moveFocus(nav.current?.querySelector<HTMLElement>(`[data-area="${area}"]`));
    },
    [nav],
  );
  const hovered = useCallback(() => nav.current?.querySelector<HTMLElement>("[data-area]:hover")?.dataset.area, [nav]);
  // Before the next page is painted.
  useLayoutEffect(() => {
    if (at.current === page) return;
    at.current = page;
    if (!hidden || !open.current) return;
    toRail(current);
    quiet.current = hovered();
    setPeeking(false);
  }, [page, current, hidden, toRail, hovered, setPeeking]);
  useEffect(() => {
    open.current = peeking;
    stays.current = held;
    // Docked, the panel always shows an area; hidden, only while it is over the page.
    shown.current = peeking ? (peekArea ?? current) : hidden ? undefined : current;
  });
  // Once people are in another area, by a click or by going back, the panel is that area's again.
  useEffect(() => {
    if (!hidden) setPeeking(false);
  }, [current, hidden, setPeeking]);
  useEffect(() => {
    const root = nav.current;
    if (!root) return;
    const doc = root.ownerDocument;
    let resting: ReturnType<typeof setTimeout> | undefined;
    let leaving: ReturnType<typeof setTimeout> | undefined;
    let over: { area: string; x: number; y: number } | undefined;
    quiet.current = hovered();
    // The pointer went into a list or a menu opened from here: closing that closes one layer, not two.
    let kept = false;
    // What someone types into a field of the panel would go to the page instead.
    const leave = () => {
      if (stays.current || kept || root.querySelector(OPENED)) return;
      if (doc.activeElement instanceof HTMLInputElement && root.contains(doc.activeElement)) leaving = setTimeout(leave, LEAVE);
      else setPeeking(false);
    };
    const stop = () => {
      clearTimeout(resting);
      over = undefined;
    };
    const onMove = (e: globalThis.PointerEvent) => {
      if (e.pointerType === "touch" || e.buttons) return stop();
      const area = (e.target as Element).closest<HTMLElement>("[data-area]")?.dataset.area;
      if (area !== quiet.current) quiet.current = undefined;
      if (!area || area === quiet.current || shown.current === area) return stop();
      if (over?.area === area && Math.hypot(e.clientX - over.x, e.clientY - over.y) < STILL) return;
      stop();
      over = { area, x: e.clientX, y: e.clientY };
      resting = setTimeout(() => {
        over = undefined;
        peek(area);
      }, REST);
    };
    const onLeave = (e: globalThis.PointerEvent) => {
      stop();
      clearTimeout(leaving);
      kept = !!root.querySelector(OPENED);
      if (e.pointerType !== "touch") leaving = setTimeout(leave, LEAVE);
    };
    const onEnter = () => {
      kept = false;
      clearTimeout(leaving);
    };
    const swallow = (e: Event) => {
      e.preventDefault();
      e.stopPropagation();
    };
    const onPress = (e: globalThis.PointerEvent) => {
      if (root.contains(e.target as Element) || doc.querySelector(COVERED)) return;
      const menu = root.querySelector(OPENED);
      // A finger that puts away the panel, or a list opened from it, means only that, not what lies under it; a drag that
      // follows brings no click.
      if (open.current && hidden && e.pointerType === "touch" && (!menu || (e.target as Element).closest("[data-sidebar-follows]"))) {
        doc.addEventListener("click", swallow, { capture: true, once: true });
        setTimeout(() => doc.removeEventListener("click", swallow, true), 500);
      }
      if (!menu) setPeeking(false);
    };
    // Docked, the chosen page's area is the one the panel already shows.
    const onChosen = (e: MouseEvent) => {
      const link = hidden && (e.target as Element).closest<HTMLAnchorElement>("[data-sidebar-panel] a[href]");
      if (!link) return;
      // Chosen by keyboard: the panel goes, and takes no focus with it.
      if (!e.detail) toRail(shown.current);
      // To another page it goes with that; people are on this one already.
      if (at.current !== undefined && link.pathname !== at.current) return;
      // Only once the link has had its click: with its panel gone first, the browser would load the whole page.
      clearTimeout(leaving);
      leaving = setTimeout(() => setPeeking(false));
    };
    const onKey = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape" || !open.current || root.querySelector(OPENED) || doc.querySelector(COVERED)) return;
      // Asked for from the page, it gives the focus back there.
      if (stays.current) return setCollapsed(true);
      toRail(shown.current);
      setPeeking(false);
    };
    const onFocus = (e: FocusEvent) => (focused.current = !!(e.target as Element).closest("[data-sidebar-panel]"));
    doc.addEventListener("focusin", onFocus);
    root.addEventListener("pointermove", onMove);
    root.addEventListener("pointerleave", onLeave);
    root.addEventListener("pointerenter", onEnter);
    root.addEventListener("click", onChosen);
    doc.addEventListener("pointerdown", onPress, true);
    // Before the menu it closes, which is gone by the time the key arrives here.
    doc.addEventListener("keydown", onKey, true);
    return () => {
      stop();
      clearTimeout(leaving);
      doc.removeEventListener("focusin", onFocus);
      root.removeEventListener("pointermove", onMove);
      root.removeEventListener("pointerleave", onLeave);
      root.removeEventListener("pointerenter", onEnter);
      root.removeEventListener("click", onChosen);
      doc.removeEventListener("pointerdown", onPress, true);
      doc.removeEventListener("keydown", onKey, true);
    };
  }, [nav, hidden, held, peek, setPeeking, setCollapsed, toRail, hovered]);
}

function useArrival(panel: RefObject<HTMLElement | null>, over: boolean) {
  useEffect(() => {
    const plate = panel.current;
    if (!over || !plate || typeof plate.animate !== "function" || reducedMotion()) return;
    plate.animate(
      [
        { opacity: 0, transform: "translateX(-12px)" },
        { opacity: 1, transform: "translateX(0)" },
      ],
      slideTiming(plate, "--k-duration-overlay"),
    );
  }, [panel, over]);
}

function Edge({ follow }: { follow: (width: number) => void }) {
  const { width, setWidth, setCollapsed } = useSidebar();
  const t = useUiText();
  const [dragging, setDragging] = useState(false);
  const end = useRef<(() => void) | null>(null);
  useEffect(() => () => end.current?.(), []);
  const grab = (e: PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    end.current?.();
    const handle = e.currentTarget;
    const from = e.clientX;
    let to: number | undefined;
    const move = (ev: globalThis.PointerEvent) => {
      const wanted = width + ev.clientX - from;
      if (to === undefined && Math.abs(wanted - width) < 3) return;
      to = wanted < SNAP ? 0 : clampWidth(wanted);
      setDragging(true);
      document.body.style.cursor = "col-resize";
      follow(to);
    };
    const done = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", done);
      handle.removeEventListener("pointercancel", done);
      document.body.style.cursor = "";
      end.current = null;
      setDragging(false);
      if (to) setWidth(to);
      else if (to === 0) setCollapsed(true, { animate: false });
    };
    handle.setPointerCapture(e.pointerId);
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", done);
    handle.addEventListener("pointercancel", done);
    end.current = done;
  };
  return (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={t("sidebar.resizeOrCollapse", "Resize sidebar; press Enter to collapse")}
      aria-valuemin={SIDEBAR_MIN}
      aria-valuemax={SIDEBAR_MAX}
      aria-valuenow={width}
      aria-valuetext={`${width} px`}
      tabIndex={0}
      onPointerDown={grab}
      onDoubleClick={() => setWidth(SIDEBAR_WIDTH)}
      onKeyDown={(e) => {
        const to = { ArrowLeft: width - 8, ArrowRight: width + 8, Home: SIDEBAR_MIN, End: SIDEBAR_MAX }[e.key];
        if (to !== undefined) setWidth(clampWidth(to));
        else if (e.key === "Enter" || e.key === " ") setCollapsed(true, { animate: false });
        else return;
        e.preventDefault();
      }}
      {...(dragging ? { "data-dragging": "" } : {})}
      className="app-sidebar-edge absolute z-10 w-6 cursor-col-resize rounded-pill focus-ring-inset"
    />
  );
}
Edge.displayName = "AppSidebar.Edge";

const STOPS = "a[href], button:not([disabled], [data-row-menu])";
const seen = (part: Element | null | undefined) =>
  part ? [...part.querySelectorAll<HTMLElement>(STOPS)].filter((el) => el.checkVisibility?.({ visibilityProperty: true }) ?? true) : [];
// The console's own single keys keep working from a row: go to, create, search the page, the shortcut sheet, hide the sidebar.
const TAKEN = new Set(["g", "c", "/", "?", "["]);
let went = 0;

/** On the way down, before a menu's button takes the arrows for itself: they walk the rail and the panel and step from one to the other; a letter jumps to the next row that starts with it. */
export function onSidebarKey(e: KeyboardEvent<HTMLElement>) {
  const at = e.target as HTMLElement;
  const nav = e.currentTarget;
  // React hands on the keys of a menu opened from here, too, though it stands elsewhere in the page.
  if (e.altKey || e.metaKey || e.ctrlKey || !nav.contains(at)) return;
  const rail = nav.querySelector("[data-sidebar-rail]");
  const beside = rail?.nextElementSibling;
  const panel = beside?.hasAttribute("inert") ? undefined : beside;
  const inRail = !!rail?.contains(at);
  const stops = seen(inRail ? rail : panel);
  const i = stops.indexOf(at);
  const current = (part: Element | null | undefined) => part?.querySelector<HTMLElement>("[aria-current]") ?? seen(part)[0];
  let to: HTMLElement | undefined;
  if (at instanceof HTMLInputElement) {
    if (e.key !== "ArrowDown") return;
    to = panel?.querySelector<HTMLElement>("li a[href]") ?? undefined;
  } else if (i < 0) return;
  else if (e.key === "ArrowDown") to = stops[(i + 1) % stops.length];
  else if (e.key === "ArrowUp") to = stops[(i - 1 + stops.length) % stops.length];
  else if (e.key === "Home") to = stops[0];
  else if (e.key === "End") to = stops.at(-1);
  else if (e.key === "ArrowRight" && inRail) to = current(panel);
  else if (e.key === "ArrowLeft" && !inRail) to = current(rail);
  else if (e.key.length === 1 && e.key !== " ") {
    const letter = e.key.toLowerCase();
    // The letter after g opens a page.
    if (e.timeStamp - went < 1200 || TAKEN.has(letter)) {
      went = letter === "g" ? e.timeStamp : 0;
      return;
    }
    to = [...stops.slice(i + 1), ...stops.slice(0, i + 1)].find((el) => el.textContent.trim().toLowerCase().startsWith(letter));
  }
  if (!to) return;
  e.preventDefault();
  e.stopPropagation();
  to.focus();
}
