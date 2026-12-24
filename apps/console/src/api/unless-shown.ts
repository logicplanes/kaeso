import type { FetchQueryOptions, QueryClient, QueryKey } from "@tanstack/react-query";

/**
 * Asks for what a page needs and has its loader wait for it, unless the page is on the screen with it (`known`, its own key
 * by default): another filter or period then leaves the header and the focus where they are, while another project waits.
 */
export function unlessShown<T, E, D, K extends QueryKey>(
  client: QueryClient,
  cause: string,
  query: FetchQueryOptions<T, E, D, K>,
  known: QueryKey = query.queryKey,
): Promise<void> | undefined {
  const asked = client.prefetchQuery(query);
  return cause === "stay" && client.getQueriesData({ queryKey: known }).some(([, data]) => data) ? undefined : asked;
}
