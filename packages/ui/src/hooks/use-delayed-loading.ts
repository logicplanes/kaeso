import { useEffect, useRef, useState } from "react";

// The library's wait before showing that something loads: 300 ms, then at least 400 ms, so quick work shows nothing and nothing flickers.
export function useDelayedLoading(loading: boolean, delay = 300, minDuration = 400): boolean {
  const [shown, setShown] = useState(loading && !delay);
  const until = useRef(0);
  useEffect(() => {
    if (loading === shown) return;
    const t = setTimeout(
      () => {
        until.current = Date.now() + minDuration;
        setShown(loading);
      },
      loading ? delay : until.current - Date.now(),
    );
    return () => clearTimeout(t);
  }, [loading, shown, delay, minDuration]);
  return shown;
}
