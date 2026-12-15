// A page opened again shows what it has at once and asks again, quietly, only for answers older than these. Moving answers
// change as requests arrive and people work (usage, request and audit logs, spend, last use); settled ones only when someone
// changes them, and a change made in the console reloads what it touches at once.
export const fresh = { moving: 60_000, settled: 5 * 60_000 } as const;
