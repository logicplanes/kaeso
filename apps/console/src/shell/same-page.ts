import { projectPath } from "./pages";

const PERIOD = ["period", "from", "to", "by", "metric"];

/** The page of another project that shows what the current one shows: the same page, on analytics with its tab and period. */
export function samePage(org: string, from: string, to: string, at: { pathname: string; search: string }): string {
  const tail = at.pathname.slice(projectPath(org, from).length);
  const section = tail.split("/")[1] ?? "";
  if (section !== "analytics") return `${projectPath(org, to)}${section ? `/${section}` : ""}`;
  const kept = new URLSearchParams([...new URLSearchParams(at.search)].filter(([k]) => PERIOD.includes(k))).toString();
  return `${projectPath(org, to)}${tail}${kept ? `?${kept}` : ""}`;
}
