import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { Outlet, useLocation, useRouterState } from "@tanstack/react-router";
import { placeOf } from "./areas";
import { PagePending } from "./route-pending-load";

/**
 * So long the last page may stay while the next place's loads: a page that is there at once then follows without a shape between
 * them. The names must not wait longer than that; the shape's bars do, as long as on every other way (styles.css).
 */
export const KEEPS = 100;

interface Shown {
  /** The address of what is on screen, which the sidebar speaks of. */
  pathname: string;
  /** The last place's page is gone and the next one's isn't there yet. */
  between: boolean;
}

const bare = (pathname: string) => pathname.replace(/(.)\/$/, "$1");
const keyOf = ({ org, project }: ReturnType<typeof placeOf>) => `${org ?? ""}/${project ?? ""}`;

const ShownContext = createContext<Shown>({ pathname: "", between: false });
const PageContext = createContext("");
const LeaveContext = createContext<() => void>(() => undefined);

/**
 * Keeps the names in the sidebar and the page beside them one place's. The address changes at once and the page only when the
 * next one has loaded; meanwhile its buttons, and a sheet left open beside it, would act on one project under another's name.
 * So both stay for a moment, and then both go: the next place's name, and its page's shape. From a phone's menu, which is gone
 * with the press, the last page never comes back into sight.
 */
export function ShownPlace({ children }: { children: ReactNode }) {
  const next = useLocation({ select: (l) => l.pathname });
  const last = useRouterState({ select: (s) => String(s.matches.at(-1)?.pathname) });
  const loads = useRouterState({ select: (s) => s.matches.some((m) => m.status === "pending") });
  const [left, setLeft] = useState<string>();
  const [from, to] = [placeOf(last), placeOf(next)];
  const here = keyOf(from);
  // Out of the console, as when the session ends, nothing is kept.
  const inside = !!to.org || to.area !== "home";
  const moves = inside && ((!!from.org && from.org !== to.org) || (!!from.project && from.project !== to.project));
  // The router shows a slow page's own shape later; ours is the same and stays, or it would start anew. A place once left comes
  // back only when the person goes back there, not when the way leads on, as from a page the person may not open.
  const waits = moves || (!!left && left !== keyOf(to) && loads);
  if (!waits && left) setLeft(undefined);
  // The last page goes when the address does, not with the press: a page with something entered on it may still ask first. Its
  // place is the next one's shape until that page is there, one and the same all the while.
  const [leaves, setLeaves] = useState<{ page: string; address: string }>();
  const gone = !!leaves && bare(next) !== bare(leaves.address);
  if (gone && last !== leaves.page && !loads) setLeaves(undefined);
  const leave = useCallback(() => setLeaves({ page: last, address: next }), [last, next]);
  useEffect(() => {
    if (!leaves || gone) return;
    // A press that led nowhere, as to a window of its own, says nothing about the next way.
    const frame = requestAnimationFrame(() => setLeaves(undefined));
    return () => cancelAnimationFrame(frame);
  }, [leaves, gone]);
  const between = (waits && !!left) || (inside && gone && (last === leaves.page || loads));
  const stays = waits && !between;
  useEffect(() => {
    if (!stays) return;
    let live = true;
    // The last page leaves for the next one's shape, never for an empty page: without it both stay until the next page is there.
    const go = () =>
      PagePending.preload().then(
        () => live && setLeft(here),
        () => undefined,
      );
    const timer = setTimeout(() => void go(), KEEPS);
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [stays, here]);
  const pathname = moves && !between ? last : next;
  // An overview's own address may end in a slash, which its links leave out.
  const page = bare(between ? next : last);
  const shown = useMemo(() => ({ pathname, between }), [pathname, between]);
  return (
    <ShownContext.Provider value={shown}>
      <PageContext.Provider value={page}>
        <LeaveContext.Provider value={leave}>{children}</LeaveContext.Provider>
      </PageContext.Provider>
    </ShownContext.Provider>
  );
}

/** What is on screen, for whatever names a place. */
export const useShown = (): Shown => useContext(ShownContext);

/** The address of the page beside the sidebar, or of the shape that stands in for it: it changes when that does, not before. */
export const usePageOnScreen = (): string => useContext(PageContext);

/** Called as a phone's menu closes for a page: that page, or its shape until it is there, stands where the menu was. */
export function useLeaveAtOnce(open: boolean): () => void {
  const leave = useContext(LeaveContext);
  const ready = useRef(false);
  useEffect(() => {
    // Without the shape the last page is better than an empty one, and the next opening asks for it again.
    if (open)
      PagePending.preload().then(
        () => void (ready.current = true),
        () => undefined,
      );
  }, [open]);
  return useCallback(() => {
    if (ready.current) leave();
  }, [leave]);
}

/** The page of the place the sidebar names. */
export function ShownPage() {
  const { between } = useShown();
  return between ? <PagePending early /> : <Outlet />;
}
