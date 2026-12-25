import { createContext, useContext, useSyncExternalStore, type RefObject } from "react";
import { usePhone } from "../../hooks/use-phone.js";
import { useSidebar } from "../sidebar/sidebar-state.js";

const WIDE = "(min-width: 1024px)";

const watchWide = (change: () => void) => {
  const query = window.matchMedia(WIDE);
  query.addEventListener("change", change);
  return () => query.removeEventListener("change", change);
};

/**
 * Whether the sidebar stands beside the page; without it the page's header is the bar that opens it. An app whose sidebar has a
 * rail keeps it in every window and on every screen but a phone's; any other sidebar needs a window of 1024px.
 */
export function useWide(): boolean {
  const { railed } = useSidebar();
  const phone = usePhone();
  const wide = useSyncExternalStore(
    watchWide,
    () => window.matchMedia(WIDE).matches,
    () => true,
  );
  return railed ? !phone : wide;
}

const pageOf = (el: Element) => el.closest("[data-tab]");

/**
 * Under 1024px a page's tabs scroll away with what they switch, but the header that draws them stands above the scroller.
 * So the header keeps them in an element of its own, which stands in the page's `AppFrame.Body` while there is one: a page
 * may swap its body with every tab, and its tabs keep their state and the keyboard's place.
 */
export function createTops() {
  const slots = new Set<HTMLElement>();
  const heads = new Map<HTMLElement, HTMLElement>();
  const place = () => {
    for (const [host, home] of heads) {
      const to = [...slots].findLast((slot) => pageOf(slot) === pageOf(home)) ?? home;
      if (host.parentNode === to) continue;
      const focused = host.contains(document.activeElement) ? (document.activeElement as HTMLElement) : null;
      to.append(host);
      focused?.focus({ preventScroll: true });
    }
  };
  return {
    head: (host: HTMLElement, home: HTMLElement) => {
      heads.set(host, home);
      place();
      return () => {
        heads.delete(host);
        host.remove();
      };
    },
    body: (slot: HTMLElement) => {
      slots.add(slot);
      place();
      return () => {
        slots.delete(slot);
        place();
      };
    },
  };
}

export interface FrameContext {
  openNav: () => void;
  closeNav: () => void;
  /** Takes back a phone's menu that moves already and isn't open yet. */
  coming: RefObject<(() => void) | null>;
  /** The button that opened the navigation, which gets the focus back when it closes. */
  toggle: RefObject<HTMLButtonElement | null>;
  /** Builds a phone's menu before the finger that opens it has lifted. */
  prepareNav: () => void;
  navOpen: boolean;
  embedded: boolean;
  sheetReady: RefObject<boolean>;
  tops: ReturnType<typeof createTops>;
  /** When a page's menu button left with the focus on it, for the next page's to take over. */
  left: RefObject<number>;
}

export const FrameCtx = createContext<FrameContext>({
  openNav: () => undefined,
  closeNav: () => undefined,
  coming: { current: null },
  toggle: { current: null },
  prepareNav: () => undefined,
  navOpen: false,
  embedded: false,
  sheetReady: { current: false },
  // Outside a frame the tabs stay in their header.
  left: { current: 0 },
  tops: { head: (host, home) => (home.append(host), () => host.remove()), body: () => () => undefined },
});
export const useAppFrame = () => useContext(FrameCtx);
