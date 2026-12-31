import type { QueryClient } from "@tanstack/react-query";
import { periodSearch, parseDay, type PeriodSearch } from "~/format/period-search";
import type { CountedBy, SplitBy } from "~/api/queries/usage-split";
import { MEASURES, type Measure } from "./measures";

/** What an address of Analytics says besides its path, which names the split. */
export type BoardSearch = PeriodSearch & {
  metric?: Measure | undefined;
  /** The group that takes the board, or `SMALL` for those too small to stand beside the others. */
  open?: string | undefined;
  /** What the open group is split into, where it isn't the first choice. */
  into?: SplitBy | undefined;
  /** The step the board is held at. */
  at?: string | undefined;
  /** Shows the period before in place of this one. */
  before?: true | undefined;
  view?: "list" | undefined;
  /** What the board is narrowed to, by split. */
  only?: Only | undefined;
};

export type Only = { [K in CountedBy]?: string };

/** No group's key: an alias may be called `small`, but nothing that names a group is two words. */
export const SMALL = "small ones";

export interface Splits {
  /** As tabs; the first is at the address without a name of its own. */
  first: readonly SplitBy[];
  /** Behind "More". */
  more: readonly SplitBy[];
}
/** The split a page or an open group begins with. */
export const usualOf = ({ first }: Splits): SplitBy => first[0] ?? "model";
export const ORG_SPLITS: Splits = {
  first: ["project", "model", "member", "provider"],
  more: ["billed_to", "route", "client", "repository", "branch"],
};
export const PROJECT_SPLITS: Splits = {
  first: ["model", "key", "member"],
  more: ["provider", "billed_to", "route", "source", "client", "repository", "branch"],
};

export const PATHS: Record<SplitBy, string> = {
  project: "projects",
  model: "models",
  member: "members",
  key: "keys",
  provider: "providers",
  billed_to: "provider-keys",
  source: "sources",
  route: "routes",
  client: "apps",
  repository: "repositories",
  branch: "branches",
  error_kind: "failures",
};
/** What a board can be narrowed to: only what is counted for as long as there is usage. */
export const COUNTED: readonly CountedBy[] = ["project", "model", "member", "key", "provider", "billed_to", "route", "source"];
export function splitAt(path: string | undefined, { first, more }: Splits): SplitBy | undefined {
  // The kinds of failure are offered only where failures are measured, and have an address all the same.
  return path === undefined ? first[0] : [...first, ...more, "error_kind" as const].find((by) => PATHS[by] === path);
}

/** The same for a page that stands: one that asks for no split the page has never gets that far. */
export const splitOr = (path: string, splits: Splits): SplitBy => splitAt(path, splits) ?? usualOf(splits);

const text = (value: unknown) => (typeof value === "string" && value.length > 0 && value.length <= 200 ? value : undefined);

export function boardSearch(s: Record<string, unknown>): BoardSearch {
  const metric = MEASURES.find((m) => m === s.metric);
  const asked = typeof s.only === "object" && s.only !== null ? (s.only as Record<string, unknown>) : {};
  const only: Only = Object.fromEntries(COUNTED.flatMap((by) => (text(asked[by]) ? [[by, asked[by]]] : [])));
  const open = text(s.open);
  const into = (Object.keys(PATHS) as SplitBy[]).find((by) => by === s.into);
  const at = parseDay(s.at) ?? (typeof s.at === "string" && /^\d{4}-\d{2}-\d{2}T\d{2}:(00|15|30|45):00Z$/.test(s.at) ? s.at : undefined);
  return {
    ...periodSearch(s),
    ...(metric ? { metric } : {}),
    ...(open ? { open } : {}),
    ...(open && into ? { into } : {}),
    ...(at ? { at } : {}),
    ...(s.before === true ? { before: true } : {}),
    ...(s.view === "list" ? { view: "list" } : {}),
    ...(Object.keys(only).length ? { only } : {}),
  };
}

/** Asks for a board's figures while its page still loads. What fails here, the page asks for itself and says. */
export const askAhead = (queryClient: QueryClient, params: { org: string; project?: string }, by: SplitBy, search: BoardSearch): Promise<void> =>
  import("./ask").then((m) => m.prefetchBoard(queryClient, params, by, search)).catch(() => undefined);
