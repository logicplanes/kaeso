import { useEffect, useLayoutEffect, useMemo, useRef, useState, type RefObject } from "react";
import { pathWithinLocale } from "~/i18n/locales";
import type { NavGroup } from "~/markdown/ast";
import { listPlaces, showCurrent } from "~/places";

/** What the list of pages shows of the page one is on. Pages go by their address without its language, so that changing it moves nothing. */
export interface ListPlace {
  page: string;
  /** Counts the pages come to from outside the list, whose row then has to be in sight. */
  arrivals: number;
  /** The pages come to from the list: what is open around them stays open, since closing it would move the row that was pressed. */
  held: string[];
  /** Counts what makes a group begin anew: open or closed at once, instead of unfolding while the list looks for its place. */
  turns: Record<string, number>;
  /** The frame was drawn anew for another language, on the same page. */
  resumed: boolean;
}

export const SIDEBAR_STORAGE_KEY = "kaeso-docs:sidebar";

export function openedByHand(group: string): boolean {
  try {
    return localStorage.getItem(`kaeso:${SIDEBAR_STORAGE_KEY}:group:${group}`) === "true";
  } catch {
    return false;
  }
}

const groupsOf = (nav: NavGroup[], pages: string[]) => nav.filter((g) => g.items.some((i) => pages.includes(pathWithinLocale(i.path)))).map((g) => g.id);

// Another language brings a frame of its own, which goes on where the last one stood.
let last: ListPlace | undefined;
let pressed: string | undefined;

export function useListPlace(nav: NavGroup[], pathname: string) {
  const page = pathWithinLocale(pathname);
  const [place, setPlace] = useState<ListPlace>(() =>
    last?.page === page ? { ...last, arrivals: 0, resumed: true } : { page, arrivals: 0, held: [page], turns: {}, resumed: false },
  );
  if (place.page !== page) {
    if (pressed === page) setPlace({ ...place, page, held: [...place.held, page] });
    else {
      const turns = { ...place.turns };
      const [was, is] = [groupsOf(nav, place.held), groupsOf(nav, [page])];
      for (const id of new Set([...was, ...is])) if (!openedByHand(id) && was.includes(id) !== is.includes(id)) turns[id] = (turns[id] ?? 0) + 1;
      setPlace({ page, arrivals: place.arrivals + 1, held: [page], turns, resumed: false });
    }
  }
  useLayoutEffect(() => {
    last = place;
    pressed = undefined;
  }, [place]);
  const handlers = useMemo(
    () => ({
      press: (href: string) => void (pressed = pathWithinLocale(href)),
      // A heading that is pressed settles its group again.
      toggle: (group: NavGroup) => setPlace((p) => ({ ...p, held: p.held.filter((h) => !groupsOf([group], [h]).length) })),
    }),
    [],
  );
  return { ...place, ...handlers };
}

function rowTop(list: HTMLElement): number | undefined {
  const row = list.querySelector('[aria-current="page"]');
  return row ? row.getBoundingClientRect().top - list.getBoundingClientRect().top : undefined;
}

/** Keeps the list where it is, and shows the current page after every way to it but the list itself. */
export function useKeptPlace(ref: RefObject<HTMLElement | null>, { page, arrivals, resumed }: ListPlace, hydrating: boolean) {
  const offset = useRef<number | undefined>(undefined);
  const stays = useRef(resumed);
  useLayoutEffect(() => {
    const list = ref.current;
    if (!list) return undefined;
    const kind = list.closest("[data-nav-sheet]") ? "sheet" : "beside";
    const comeIntoSight = () => {
      if (!list.scrollTop) list.scrollTop = listPlaces.get(kind) ?? 0;
      showCurrent(list);
    };
    // A list the build wrote already stands right, and somebody may have scrolled on since.
    if (stays.current && kind === "beside") list.scrollTop = listPlaces.get(kind) ?? 0;
    else if (!list.scrollTop) comeIntoSight();
    offset.current = rowTop(list);
    let height = list.clientHeight;
    const shown = new ResizeObserver(() => {
      if (!height && list.clientHeight) comeIntoSight();
      height = list.clientHeight;
    });
    shown.observe(list);
    const onScroll = () => {
      if (list.clientHeight) listPlaces.set(kind, list.scrollTop);
    };
    list.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      shown.disconnect();
      list.removeEventListener("scroll", onScroll);
    };
  }, [ref]);
  // The groups somebody opened come with React: what they add over the current page's row doesn't push it down.
  useLayoutEffect(() => {
    const list = ref.current;
    if (hydrating || !list) return;
    const [was, is] = [offset.current, rowTop(list)];
    if (was !== undefined && is !== undefined) list.scrollTop += is - was;
  }, [ref, hydrating]);
  useLayoutEffect(() => {
    if (arrivals && ref.current) showCurrent(ref.current);
  }, [ref, arrivals]);
  const top = useRef(0);
  useLayoutEffect(() => {
    if (ref.current) top.current = ref.current.scrollTop;
  }, [ref, page, arrivals]);
  // A row that becomes the current one may bring itself into view; what is right was settled above.
  useEffect(() => {
    if (ref.current) ref.current.scrollTop = top.current;
  }, [ref, page, arrivals]);
}
