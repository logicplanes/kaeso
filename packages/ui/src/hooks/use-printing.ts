import { useEffect, useState } from "react";
import { flushSync } from "react-dom";

/** Whether the browser is drawing the page for paper, where nobody scrolls: a list that holds only the rows in view then needs all of them. */
export function usePrinting(): boolean {
  const [printing, setPrinting] = useState(false);
  useEffect(() => {
    // The browser draws right after this event, before React would get to it.
    const start = () => flushSync(() => setPrinting(true));
    const end = () => setPrinting(false);
    window.addEventListener("beforeprint", start);
    window.addEventListener("afterprint", end);
    return () => {
      window.removeEventListener("beforeprint", start);
      window.removeEventListener("afterprint", end);
    };
  }, []);
  return printing;
}
