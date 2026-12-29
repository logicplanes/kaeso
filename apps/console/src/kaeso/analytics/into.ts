import type { SplitBy } from "~/api/queries/usage-split";
import type { Splits } from "./address";

const ORDER: readonly SplitBy[] = ["model", "project", "member", "key", "provider", "billed_to", "route", "source", "client", "repository", "branch"];
const TABS = 3;

/** What an open group can be split into: everything the page can be split by but itself, the first three as tabs. */
export function intoOf(by: SplitBy, project: string | undefined): Splits {
  // Keys and sources belong to a project: only within one do they have names.
  const all = ORDER.filter((x) => x !== by && !(project && x === "project") && (project || by === "project" || (x !== "key" && x !== "source")));
  return { first: all.slice(0, TABS), more: all.slice(TABS) };
}
