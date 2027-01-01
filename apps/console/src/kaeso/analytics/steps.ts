import { useRouter } from "@tanstack/react-router";
import { boardSearch, type BoardSearch } from "./address";

declare module "@tanstack/react-router" {
  interface HistoryState {
    /** The board's addresses right behind this one, the nearest last. */
    steps?: string[];
  }
}

/**
 * Changes what the address of a board says. A `step` is one the browser's Back undoes. `back` undoes it from the page itself: it
 * goes back to where the step was taken from, so opening and closing leaves nothing behind. Everything else changes in place.
 * Every change builds on the newest address, not on the one last drawn: two quick presses both count.
 */
export function useSteps(): (next: BoardSearch, how?: "step" | "back") => void {
  const router = useRouter();
  return (next, how) => {
    if (how === "back") {
      const { search, state } = router.latestLocation;
      const steps = state.steps ?? [];
      const behind = steps.lastIndexOf(JSON.stringify({ ...boardSearch(search), ...next }));
      if (behind >= 0) return router.history.go(behind - steps.length);
    }
    let before: BoardSearch = {};
    void router.navigate({
      to: ".",
      search: (now: Record<string, unknown>) => ({ ...(before = boardSearch(now)), ...next }),
      replace: how !== "step",
      state: ({ steps = [] }) => ({ steps: how === "step" ? [...steps, JSON.stringify(before)] : steps }),
    });
  };
}
