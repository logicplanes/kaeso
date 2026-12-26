import { isApiError } from "./errors";

export interface Page<T> {
  data: T[];
  has_more: boolean;
  next_cursor?: string | null | undefined;
}

export function nextPageParam<T>(page: Page<T>): string | undefined {
  return page.has_more && page.next_cursor ? page.next_cursor : undefined;
}

export const refetchOnFocusWhileOnePage = (query: { state: { data: { pages: readonly unknown[] } | undefined } }): boolean =>
  (query.state.data?.pages.length ?? 0) <= 1;

export const unarchived = <T extends { archived_at?: string | null | undefined }>(list: T[]): T[] => list.filter((item) => !item.archived_at);

export async function allPages<T>(fetchPage: (after: string | undefined) => Promise<Page<T>>): Promise<T[]> {
  const out: T[] = [];
  let after: string | undefined;
  do {
    const page = await fetchPage(after);
    out.push(...page.data);
    after = nextPageParam(page);
  } while (after);
  return out;
}

const PAGE = 100;
let atOnce = 1000;

/**
 * Every row of a list whose rows are short, in one answer where up to a thousand fit. During an update of several gateways an
 * older one may answer, which gives a hundred at most: the list goes on from there page by page, as does every other until the
 * console is loaded anew.
 */
export const wholeList = <T>(fetchPage: (page: { limit: number; after?: string }) => Promise<Page<T>>): Promise<T[]> =>
  allPages((after) => {
    const page = after ? { after } : {};
    return fetchPage({ limit: atOnce, ...page }).catch((error: unknown) => {
      if (!isApiError(error) || error.status !== 400 || error.param !== "limit") throw error;
      atOnce = PAGE;
      return fetchPage({ limit: PAGE, ...page });
    });
  });
