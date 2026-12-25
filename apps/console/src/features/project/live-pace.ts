const LIVE = 5_000;
const RESTING = 30_000;
const QUIET_AFTER = 5 * 60_000;

/** How soon to ask for the newest requests again: every few seconds while some arrive, and slower once none did for five minutes. A hidden tab doesn't ask at all. */
export function livePace(): (query: { state: { data?: { id: string }[] | undefined } }) => number {
  let newest: string | undefined;
  let since = Date.now();
  return ({ state }) => {
    const id = state.data?.[0]?.id;
    if (id !== newest) {
      newest = id;
      since = Date.now();
    }
    return Date.now() - since < QUIET_AFTER ? LIVE : RESTING;
  };
}
