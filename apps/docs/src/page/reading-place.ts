import { useEffect, useLayoutEffect, type RefObject } from "react";
import { useLocation, useRouter } from "@tanstack/react-router";
import { readingPlaces } from "~/places";

/** Going back leads to where one had been reading. A page come to for the first time starts at its top, or at the heading its address names. */
export function useReadingPlace(body: RefObject<HTMLElement | null>, path: string): void {
  const router = useRouter();
  // While the next page loads, the address is already its own: until then this page's place is settled.
  const entry = useLocation({ select: (l) => ((l.pathname.replace(/\/+$/, "") || "/") === path ? (l.state as { __TSR_key?: string }).__TSR_key : undefined) });
  useLayoutEffect(() => {
    const el = body.current;
    if (!el || !entry) return undefined;
    const settle = () => {
      const top = readingPlaces.get(entry);
      if (top !== undefined) el.scrollTo({ top, behavior: "instant" });
      return top;
    };
    settle();
    // The router leads to the heading of every address that names one, on the way back too.
    const stop = router.subscribe("onRendered", () => {
      if (settle() === undefined) readingPlaces.set(entry, el.scrollTop);
    });
    const onScroll = () => {
      readingPlaces.delete(entry);
      readingPlaces.set(entry, el.scrollTop);
    };
    el.addEventListener("scroll", onScroll, { passive: true });
    return () => {
      stop();
      el.removeEventListener("scroll", onScroll);
    };
  }, [router, body, entry]);
  useEffect(() => {
    const id = decodeURIComponent(location.hash.slice(1));
    if (id && entry && !readingPlaces.has(entry)) document.getElementById(id)?.scrollIntoView();
  }, [path, entry]);
}
