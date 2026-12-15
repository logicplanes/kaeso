// Moving answers change as requests arrive and people work (usage, logs, spend, last use); settled ones only through
// changes, which reload what they touch, so a page opened again needn't ask for them before five minutes.
export const fresh = { moving: 60_000, settled: 5 * 60_000 } as const;
