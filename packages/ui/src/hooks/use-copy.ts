import { useCallback, useEffect, useRef, useState } from "react";
import { copyText } from "../utils/copy-text.js";

export function useCopy(duration = 1200): { copied: boolean; copy: (text: string) => Promise<boolean> } {
  const [copied, setCopied] = useState(false);
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const copy = useCallback(
    async (text: string) => {
      if (!(await copyText(text))) return false;
      setCopied(true);
      clearTimeout(timer.current);
      timer.current = setTimeout(() => setCopied(false), duration);
      return true;
    },
    [duration],
  );
  return { copied, copy };
}
