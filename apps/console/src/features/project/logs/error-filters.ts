import type { ErrorGroupView } from "~/api/generated/types";

const MAX_MESSAGE = 200;

/**
 * The part of a message that names the failure, before its first number or id, so it finds
 * the same failure with other numbers: "Rate limit reached; retry after 12 s" → "Rate limit
 * reached; retry after". Nothing when the message starts with one.
 */
export function messagePrefix(message: string): string | undefined {
  const cut = message.search(/req_|[0-9]/);
  const head = (cut < 0 ? message : message.slice(0, cut)).replace(/[\s([{:;,.-]+$/, "").trim();
  return head ? head.slice(0, MAX_MESSAGE) : undefined;
}

/** The filters a row of the most common errors sets, to list the requests it counts; none it leaves unset. */
export function filtersOf(g: ErrorGroupView): { error: string | undefined; status: number; provider: string | undefined; error_message: string | undefined } {
  return {
    error: g.error_kind || undefined,
    status: g.status,
    provider: g.provider || undefined,
    error_message: messagePrefix(g.example),
  };
}
