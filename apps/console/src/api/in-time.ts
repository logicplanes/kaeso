import type { FetchQueryOptions, QueryClient, QueryKey } from "@tanstack/react-query";

// Longer than a slow connection takes for one answer, and short enough that a list that hangs doesn't hold the page back.
const LIMIT = 2_000;

/** Asks for something that shapes a page and waits for its first answer, though never long; what is cached already waits for nothing. */
export async function inTime<T, E, D, K extends QueryKey>(client: QueryClient, query: FetchQueryOptions<T, E, D, K>): Promise<void> {
  const known = client.getQueryData(query.queryKey) !== undefined;
  const asked = client.prefetchQuery(query);
  if (known) return;
  let timer: ReturnType<typeof setTimeout> | undefined;
  await Promise.race([asked, new Promise<void>((done) => (timer = setTimeout(done, LIMIT)))]);
  clearTimeout(timer);
}
