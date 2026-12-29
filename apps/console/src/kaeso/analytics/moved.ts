import { notFound, redirect } from "@tanstack/react-router";
import type { SplitBy } from "~/api/queries/usage-split";
import { boardSearch, ORG_SPLITS, PATHS, PROJECT_SPLITS, type BoardSearch, type Splits } from "./address";

// What a breakdown's address was by before the board, and where that is a tab or a split now.
const BREAKDOWNS: Record<string, SplitBy> = {
  project: "project",
  model: "model",
  key: "key",
  member: "member",
  route: "route",
  source: "source",
  client: "client",
  repository: "repository",
  branch: "branch",
};

/**
 * Where an address from before the board leads, with its period and measure, or `undefined` for one that needs no other: saved
 * and shared links go on working. Failures were a page of their own, and so was what requests cost and use.
 */
export function movedView(view: string, s: Record<string, unknown>, splits: Splits): { view: string | undefined; search: BoardSearch } | undefined {
  const search = boardSearch(s);
  if (view === "reliability") return { view: undefined, search: { ...search, metric: "errors" } };
  if (view === "efficiency") return { view: undefined, search: { ...search, metric: "tokens", view: "list" } };
  if (view !== "breakdown") return undefined;
  const by = s.by === undefined && splits === ORG_SPLITS ? "billed_to" : BREAKDOWNS[String(s.by)];
  const known = by && [...splits.first, ...splits.more].includes(by) && by !== splits.first[0];
  return { view: known ? PATHS[by] : undefined, search };
}

/** Leads on from an address that names no split of today's: to where it is now, or to the page that says there is none. */
export function leadOn({ org, project, view }: { org: string; project?: string; view: string }, asked: Record<string, unknown>): never {
  const moved = movedView(view, asked, project ? PROJECT_SPLITS : ORG_SPLITS);
  if (!moved) throw notFound();
  const at = { search: moved.search, replace: true } as const;
  if (project)
    throw moved.view
      ? redirect({ to: "/orgs/$org/projects/$project/analytics/$view", params: { org, project, view: moved.view }, ...at })
      : redirect({ to: "/orgs/$org/projects/$project/analytics", params: { org, project }, ...at });
  throw moved.view
    ? redirect({ to: "/orgs/$org/analytics/$view", params: { org, view: moved.view }, ...at })
    : redirect({ to: "/orgs/$org/analytics", params: { org }, ...at });
}
