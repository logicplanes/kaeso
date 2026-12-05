/**
 * Whether a query a page waits for hasn't answered yet. Only its first answer counts: a query that failed goes back to
 * pending when a part of the page fetches it again on mounting, and the page mustn't fall back to its loading shape then.
 */
export const awaitingFirst = (q: { isPending: boolean; errorUpdateCount: number }): boolean => q.isPending && q.errorUpdateCount === 0;
