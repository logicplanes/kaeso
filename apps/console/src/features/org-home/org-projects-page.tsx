import { useState } from "react";
import { useQueries, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Badge, Button, Empty, List, Select, Sparkline, Text, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { formatDate, formatNumber } from "@logicplanes/kaeso-ui/format";
import { orgProjectsQuery } from "~/api/queries/projects";
import { orgUsageQuery } from "~/api/queries/usage";
import { useOrgRights } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { usePageCreateAction } from "~/shell/create-action";
import { ScopeTabs, type Scope } from "~/kaeso/scope-tabs";
import { shiftDay } from "~/format/period";
import { dayKey } from "~/format/zone";
import { resolvePeriod } from "~/format/presets";
import { OrgHeader } from "~/shell/org-header";
import { projectPath } from "~/shell/pages";
import { CreateProjectDialog } from "./create-project-dialog";
import { useOrgMoney } from "~/kaeso/org-money";
import { UsageCost } from "~/kaeso/media-usage";
import { ProjectPicture } from "~/kaeso/project-picture";
import { byBucket } from "~/kaeso/usage-panels";
import { useBelowDesktop, usePhone } from "~/shell/use-phone";
import { t } from "~/i18n";
import { compareNames } from "~/format/collate";
import { Skeleton } from "@logicplanes/kaeso-ui";

// One request per project: beyond this many the rows below stay without a trend.
const TRENDS = 24;
const TREND_DAYS = 14;

export type ProjectsSort = "requests" | "cost";

export interface OrgProjectsSearch {
  create?: boolean;
  sort?: ProjectsSort;
}

export function OrgProjectsPage({ org, search }: { org: string; search: OrgProjectsSearch }) {
  const navigate = useNavigate();
  const rights = useOrgRights(org);
  const canCreate = rights.has("projects.create");
  const [scope, setScope] = useState<Scope>("active");
  const [query, setQuery] = useState("");
  const [creating, setCreating] = useState(!!search.create && canCreate);
  const projects = useQuery(orgProjectsQuery(org, scope !== "active"));
  const last30 = resolvePeriod({});
  const seesUsage = rights.has("usage.org.view");
  const seesCost = seesUsage && rights.has("costs.org.view");
  const usage = useQuery({ ...orgUsageQuery(org, last30.from, last30.to, "project"), enabled: seesUsage });
  // Requests or cost in the same 30 days the subtitles show; without the right to see them, by name.
  const sort = seesUsage && (search.sort !== "cost" || seesCost) ? search.sort : undefined;
  usePageCreateAction(canCreate ? { label: t("orgHome.createProject", "Create project"), run: () => setCreating(true) } : null);

  const closeCreate = () => {
    setCreating(false);
    if (search.create) void navigate({ to: "/orgs/$org/projects", params: { org }, search: search.sort ? { sort: search.sort } : {}, replace: true });
  };
  const setSort = (v: string) =>
    void navigate({
      to: "/orgs/$org/projects",
      params: { org },
      search: v === "requests" || v === "cost" ? { sort: v } : {},
      replace: true,
    });
  const amount = (id: string): number => {
    const row = usage.data?.find((r) => r.key === id);
    return sort === "cost" ? Number(row?.converted_cost ?? 0) : (row?.requests ?? 0);
  };
  const all = [...(projects.data ?? [])].sort((a, b) => (sort ? amount(b.id) - amount(a.id) : 0) || compareNames(a.name, b.name));
  // Not even an archived one, so there is nothing to choose between.
  const nothing = useQuery(orgProjectsQuery(org, true)).data?.length === 0;
  const bare = nothing || (projects.isSuccess && all.length === 0 && scope !== "archived" && !query.trim());
  const words = query.trim().toLocaleLowerCase();
  const list = all.filter((p) => (scope !== "archived" || p.archived_at) && (!words || p.name.toLocaleLowerCase().includes(words)));
  const phone = usePhone();
  // Beside a sidebar on a narrower window the trend would cut the requests and the names short.
  const showsTrend = !useBelowDesktop();
  const money = useOrgMoney(org);
  const today = dayKey(new Date());
  const trendFrom = shiftDay(today, -(TREND_DAYS - 1));
  const trends = useQueries({
    queries: list.slice(0, TRENDS).map((p) => ({ ...orgUsageQuery(org, trendFrom, today, "day", p.id), enabled: seesUsage && showsTrend, retry: false })),
  });
  const showsFigures = seesUsage && (showsTrend || seesCost);
  const figures = (id: string, name: string, i: number) => {
    const days = trends[i]?.data;
    const row = usage.data?.find((r) => r.key === id);
    return (
      <span className="flex items-center gap-24">
        {showsTrend && (
          <span className="flex w-120 items-center">
            {days && (
              <Sparkline
                values={byBucket(days, trendFrom, today).map((d) => d.row?.requests ?? 0)}
                fluid
                fromZero
                partial={{ ongoing: true }}
                aria-label={t("orgHome.projectTrend", "{project}: requests per day, the last 14 days", { project: name })}
              />
            )}
          </span>
        )}
        {seesCost && (
          <span className={phone ? undefined : "flex w-96 justify-end"}>
            {usage.isPending ? (
              <Skeleton shape="word" className="w-48" />
            ) : row ? (
              <UsageCost row={row} money={money} />
            ) : (
              <Text tabular>{usage.data ? money.period("0") : "—"}</Text>
            )}
          </span>
        )}
      </span>
    );
  };
  const requests = (id: string) => {
    // The line holds its place while the usage loads, so the rows keep their height when it arrives.
    if (seesUsage && usage.isPending) return <Skeleton shape="word" className="w-140" />;
    if (!usage.data) return undefined;
    const n = usage.data.find((r) => r.key === id)?.requests ?? 0;
    return n
      ? t("orgHome.requestsIn30Days", "{count, plural, one {# request in 30 days} other {{formatted} requests in 30 days}}", {
          count: n,
          formatted: formatNumber(n),
        })
      : t("orgHome.noRequestsIn30Days", "No requests in 30 days");
  };

  return (
    <>
      <OrgHeader
        org={org}
        page={t("common.projects", "Projects")}
        tabs={!nothing && <ScopeTabs label={t("common.projects", "Projects")} value={scope} onChange={setScope} />}
        actions={
          bare ? undefined : canCreate ? (
            <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setCreating(true)}>
              {t("orgHome.createProject", "Create project")}
            </Button>
          ) : null
        }
      />
      <AppFrame.Body
        padding="list"
        top={
          !bare && (
            <Toolbar
              end={
                seesUsage && (
                  <Select
                    aria-label={t("orgHome.sort", "Sort")}
                    size="sm"
                    icon={icons.sort}
                    value={sort ?? "name"}
                    onValueChange={setSort}
                    options={[
                      { value: "name", label: t("orgHome.sortName", "Name") },
                      { value: "requests", label: t("orgHome.sortRequests", "Most requests") },
                      ...(seesCost ? [{ value: "cost", label: t("orgHome.sortCost", "Highest cost") }] : []),
                    ]}
                  />
                )
              }
            >
              <Toolbar.Search
                aria-label={t("orgHome.searchProjects", "Search projects")}
                placeholder={t("orgHome.projectName", "Project name")}
                value={query}
                onValueChange={setQuery}
              />
            </Toolbar>
          )
        }
      >
        {projects.isError && all.length === 0 ? (
          <LoadFailed query={projects} title={t("orgHome.projectsFailed", "The projects couldn't load")} />
        ) : (
          <List
            aria-label={t("common.projects", "Projects")}
            loading={projects.isPending}
            ghost={{ leading: true }}
            empty={
              words ? (
                <Empty
                  icon={icons.search}
                  title={t("orgHome.noProjectsMatch", "No projects match “{query}”", { query: query.trim() })}
                  description={t("orgHome.searchAnotherProject", "Search by another project name.")}
                  actions={
                    <Button size="sm" onClick={() => setQuery("")}>
                      {t("orgHome.clearSearch", "Clear search")}
                    </Button>
                  }
                />
              ) : scope === "archived" && !nothing ? (
                <Empty
                  icon={icons.project}
                  title={t("orgHome.noArchivedProjects", "No archived projects")}
                  description={t("orgHome.noArchivedProjectsHint", "Archived projects stay here with their history; their keys no longer work.")}
                />
              ) : (
                <Empty
                  icon={icons.project}
                  title={rights.has("projects.view.all") ? t("orgHome.noProjectsYet", "No projects yet") : t("orgHome.noProjects", "No projects you can see")}
                  description={
                    rights.has("projects.view.all")
                      ? t("orgHome.noProjectsYetHint", "A project holds the keys, models and limits of one app or team.")
                      : t("orgHome.noProjectsHint", "Projects you belong to are listed here.")
                  }
                  actions={
                    canCreate ? (
                      <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setCreating(true)}>
                        {t("orgHome.createProject", "Create project")}
                      </Button>
                    ) : null
                  }
                />
              )
            }
            items={list.map((p, i) => ({
              id: p.id,
              textValue: p.name,
              title: p.name,
              subtitle: requests(p.id),
              leading: <ProjectPicture org={org} project={p} />,
              meta:
                p.archived_at || showsFigures ? (
                  <>
                    {p.archived_at && <Badge>{t("common.archived", "Archived")}</Badge>}
                    {showsFigures && figures(p.id, p.name, i)}
                  </>
                ) : undefined,
              // A phone's row has no room for a date nobody acts on beside the requests.
              date:
                phone && !p.archived_at ? undefined : (
                  <span className={phone ? undefined : "inline-block min-w-140 text-right"}>
                    {p.archived_at
                      ? t("orgHome.archivedOn", "Archived {date}", { date: formatDate(p.archived_at) })
                      : t("orgHome.createdOn", "Created {date}", { date: formatDate(p.created_at) })}
                  </span>
                ),
            }))}
            onOpen={(item) => void navigate({ href: projectPath(org, item.id) })}
          />
        )}
      </AppFrame.Body>
      {creating && <CreateProjectDialog org={org} onClose={closeCreate} />}
    </>
  );
}
