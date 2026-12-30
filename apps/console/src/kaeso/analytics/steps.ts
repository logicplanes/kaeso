import { useRouter } from "@tanstack/react-router";
import type { BoardSearch } from "./address";

declare module "@tanstack/react-router" {
  interface HistoryState {
    /** The board's addresses right behind this one, the nearest last. */
    steps?: string[];
  }
}

/**
 * Changes what the address of a board says. A `step` is one the browser's Back undoes. `back` undoes it from the page itself: it
 * goes back to where the step was taken from, so opening and closing leaves nothing behind. Everything else changes in place.
 */
export function useSteps(search: BoardSearch): (next: BoardSearch, how?: "step" | "back") => void {
  const router = useRouter();
  return (next, how) => {
    const to = { ...search, ...next };
    const steps = router.history.location.state.steps ?? [];
    const behind = how === "back" ? steps.lastIndexOf(JSON.stringify(to)) : -1;
    if (behind >= 0) router.history.go(behind - steps.length);
    else void router.navigate({ to: ".", search: to, replace: how !== "step", state: { steps: how === "step" ? [...steps, JSON.stringify(search)] : steps } });
  };
}
