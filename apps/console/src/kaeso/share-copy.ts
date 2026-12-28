import { useCallback, useEffect, useRef, useState } from "react";
import { copyText } from "@logicplanes/kaeso-ui/utils";

/**
 * Copies an address that is still on its way. Safari lets a page write to the clipboard only while a press is being answered,
 * so the clipboard gets the promise in the press itself and waits for it; where it takes none, the text is written once it is here.
 */
export async function copyLater(text: Promise<string>): Promise<boolean> {
  try {
    if (typeof ClipboardItem !== "undefined" && navigator.clipboard?.write) {
      const blob = text.then((s) => new Blob([s], { type: "text/plain" }));
      const written = navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
      // Not every browser waits for the text before it says that it was written, or notices one that never comes.
      await Promise.all([written, blob]);
      return true;
    }
  } catch {
    // Refused, or a browser that takes no promise: below it is tried with the text itself.
  }
  return copyText(await text);
}

/** Says that something was copied for as long as one looks at it. */
export function useCopied(duration = 2000): [string | null, (what: string) => void] {
  const [copied, setCopied] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const say = useCallback(
    (what: string) => {
      setCopied(what);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(null), duration);
    },
    [duration],
  );
  return [copied, say];
}
