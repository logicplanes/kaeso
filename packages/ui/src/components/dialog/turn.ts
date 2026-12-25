import { useState } from "react";

const reduced = () => typeof window === "undefined" || !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

/** From which side the page of a dialog at `index` comes, or null for the first one and with reduced motion. */
export function useTurn(index: number): "forward" | "back" | null {
  const [turn, setTurn] = useState<{ index: number; enter: "forward" | "back" | null }>({ index, enter: null });
  if (turn.index !== index) setTurn({ index, enter: reduced() ? null : index > turn.index ? "forward" : "back" });
  return turn.enter;
}
