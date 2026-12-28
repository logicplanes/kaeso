import { useState, type ReactNode } from "react";
import { Late } from "~/shell/late";

/**
 * A window whose code comes with the first press that opens it. When that can't be fetched, as in a page that was open while
 * Kaeso updated, the window closes, the page stays and the shell says what is missing; the next press tries again.
 */
export function OnAsk({ open, onFail, children }: { open: boolean; onFail: () => void; children: ReactNode }) {
  const [asked, setAsked] = useState(open);
  if (open && !asked) setAsked(true);
  return (
    asked && (
      <Late asked={open} onFail={onFail}>
        {children}
      </Late>
    )
  );
}
