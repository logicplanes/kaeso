import { projectPath } from "./pages";

const KEPT = ["period", "from", "to", "metric", "view"];

/** The page of another project that shows what the current one shows: the same page, on analytics with its split, measure, period and view. */
export function samePage(org: string, from: string, to: string, at: { pathname: string; search: string }): string {
  const tail = at.pathname.slice(projectPath(org, from).length);
  const section = tail.split("/")[1] ?? "";
  if (section !== "analytics") return `${projectPath(org, to)}${section ? `/${section}` : ""}`;
  const kept = new URLSearchParams([...new URLSearchParams(at.search)].filter(([k]) => KEPT.includes(k))).toString();
  return `${projectPath(org, to)}${tail}${kept ? `?${kept}` : ""}`;
}
