import { useState } from "react";

// After a key the page is there at once, as everything a key opens: who types ahead of it is never kept waiting.
const still = () =>
  typeof window === "undefined" ||
  !document.documentElement.hasAttribute("data-k-pointer") ||
  !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

/** From which side the page of a dialog at `index` comes, or null for the first one, after a key and with reduced motion. */
export function useTurn(index: number): "forward" | "back" | null {
  const [turn, setTurn] = useState<{ index: number; enter: "forward" | "back" | null }>({ index, enter: null });
  if (turn.index !== index) setTurn({ index, enter: still() ? null : index > turn.index ? "forward" : "back" });
  return turn.enter;
}
