import type { Overview, OverviewNeed } from "~/api/generated/types";
import { projectRightsAs, viewingAs, type ViewAs } from "./view-as";

/** The right it takes to see each kind of thing that waits for somebody, in the organization or in a project it hits. */
const SEEN_WITH: Record<OverviewNeed["kind"], { org: string } | { project: string }> = {
  provider_key: { org: "provider_credentials.view" },
  budget: { project: "limits.view" },
  model_retiring: { project: "usage.view" },
  model_line: { project: "models.view" },
  tool_change: { org: "mcp_servers.view" },
  mcp_sign_in: { org: "mcp_servers.view" },
  key_expiring: { project: "keys.all.view" },
  webhook_off: { org: "webhooks.view" },
  failures: { project: "usage.view" },
};

const COSTS = new Set(["cost", "projected_cost", "budget"]);

/** The same answer as the gateway gives without the right to costs: every cost, and the month's budget, is `null`. */
const withoutCosts = <T>(part: T): T => JSON.parse(JSON.stringify(part), (key, value: unknown) => (COSTS.has(key) ? null : value)) as T;

/** What only some may see of a need: how many requests failed, and why. */
function asSeen(need: OverviewNeed, inProject: (id: string, right: string) => boolean): OverviewNeed {
  const some = (right: string) => need.projects.some((id) => inProject(id, right));
  if (need.kind === "provider_key" && !some("usage.view")) return { ...need, failed_today: null };
  if (need.kind === "failures" && !some("logs.metadata.view")) return { ...need, reason: null };
  return need;
}

/**
 * An overview as the member or role being previewed would see it: the gateway answers with the rights of who previews, so what the
 * other may not see goes here. Nothing can be acted on in a preview.
 */
export function overviewAs(org: string, project: string | undefined, overview: Overview, view: ViewAs | null = viewingAs()): Overview {
  if (!view || view.org !== org) return overview;
  const inProject = (id: string, right: string) => projectRightsAs(org, id, view)?.rights.has(right) ?? false;
  const usage = project ? inProject(project, "usage.view") : view.rights.includes("usage.org.view");
  const costs = project ? inProject(project, "costs.view") : view.rights.includes("costs.org.view");
  const limits = project ? inProject(project, "limits.view") : view.rights.includes("org.limits.view");
  const shown = <T>(part: T): T | null => (usage && part ? (costs ? part : withoutCosts(part)) : null);
  const data = overview.needs.data.flatMap((need): OverviewNeed[] => {
    const seen = need.kind === "budget" && (need.level === "org" || need.level === "group") ? { org: "org.limits.view" } : SEEN_WITH[need.kind];
    if ("org" in seen) return view.rights.includes(seen.org) ? [{ ...asSeen(need, inProject), can_act: false }] : [];
    const projects = need.projects.filter((id) => inProject(id, seen.project));
    return projects.length ? [{ ...asSeen(need, inProject), projects, projects_total: projects.length, can_act: false }] : [];
  });
  const month = shown(overview.month) ?? null;
  return {
    ...overview,
    today: shown(overview.today) ?? null,
    month: month && !limits ? { ...month, budget: null } : month,
    needs: { ...overview.needs, data, total: data.length },
  };
}
