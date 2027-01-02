import { redirect } from "@tanstack/react-router";
import type { QueryClient } from "@tanstack/react-query";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { keptWhileReadOnly } from "~/auth/rights";
import { membershipsQuery, projectRightsQuery, sessionQuery } from "~/auth/session";
import { writeLast } from "~/shell/last";
import { PROJECT_PAGES, mayOpen, type ProjectPage } from "~/shell/pages";
import { homeOrg } from "~/shell/place";
import { toast } from "~/shell/toast";

export async function goHome(queryClient: QueryClient): Promise<void> {
  const org = homeOrg(await queryClient.ensureQueryData(membershipsQuery));
  if (org) throw redirect({ to: "/orgs/$org", params: { org } });
}

export async function projectGate({
  context: { queryClient },
  params: { org, project },
  location,
  preload,
}: {
  context: { queryClient: QueryClient };
  params: { org: string; project: string };
  location: { pathname: string };
  preload: boolean;
}): Promise<void> {
  const session = await queryClient.ensureQueryData(sessionQuery);
  // The sidebar's list of projects comes page by page: it starts here, but no page waits for all of an organization's projects.
  void queryClient.ensureQueryData(orgProjectsQuery(org)).catch(() => undefined);
  const [{ rights }] = await Promise.all([
    queryClient.ensureQueryData(projectRightsQuery(session, org, project)),
    queryClient.ensureQueryData(projectQuery(org, project)),
  ]);
  const readOnly = session.memberships.find((m) => m.org_id === org)?.org_state === "scheduled_for_deletion";
  const opens = (page: ProjectPage) => mayOpen(page, { has: (right) => rights.has(right) && (!readOnly || keptWhileReadOnly(right)) });
  const base = `/orgs/${org}/projects/${project}`;
  const page = PROJECT_PAGES.find((p) => p.path === (location.pathname.slice(base.length).split("/")[1] ?? ""));
  // Request logs can be switched off for the install, so a person lands there only when no other page is theirs.
  const first = PROJECT_PAGES.find((p) => p.id !== "logs" && opens(p)) ?? PROJECT_PAGES.find(opens);
  if (page && first && !opens(page)) {
    if (!preload && page.path) {
      const right = page.right;
      void import("~/auth/needs-right").then(async (m) => toast(await m.explainMissingRight(queryClient, org, project, right)));
    }
    throw redirect({ href: first.path ? `${base}/${first.path}` : base, replace: true });
  }
  if (!preload) writeLast({ org, project });
}
