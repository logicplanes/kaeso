import { lazy } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Empty, Tabs, icons } from "@logicplanes/kaeso-ui";
import { useNeedsRight } from "~/auth/needs-right";
import { orgProjectsQuery } from "~/api/queries/projects";
import { usageSpanQuery } from "~/api/queries/usage";
import type { PeriodSearch } from "~/format/period";
import { presetDays } from "~/format/presets";
import { ControlRoom } from "~/kaeso/overview/control-room";
import { useOverview } from "~/kaeso/overview/data";
import type { Dimension } from "~/kaeso/overview/metrics";
import { ORG_VIEWS, ownGrouping, type OrgAnalyticsSearch, type OrgView } from "~/kaeso/overview/views";
import { DimensionView } from "~/kaeso/overview/dimension";
import { Efficiency, Reliability } from "~/kaeso/overview/sections";
import { viewTitle } from "~/kaeso/overview/view-title";
import { OrgHeader } from "~/shell/org-header";
import { PeriodPicker } from "~/kaeso/period-picker";
import { Share } from "~/kaeso/share";
import { t } from "~/i18n";
import { Late } from "~/shell/late";
import { MissingPart } from "~/shell/missing-part";

const OrgUsageBreakdown = lazy(() => import("./org-usage-breakdown").then((m) => ({ default: m.OrgUsageBreakdown })));

const DIM: Partial<Record<OrgView, Dimension>> = { projects: "project", models: "model", members: "member" };

export function OrgAnalyticsPage({ org, search, view }: { org: string; search: OrgAnalyticsSearch; view?: OrgView | undefined }) {
  const navigate = useNavigate();
  const by = search.by ?? "project";
  const o = useOverview({ org }, search, ownGrouping(view && DIM[view], view, by));
  const needs = useNeedsRight(org);
  const span = useQuery({ ...usageSpanQuery(org), enabled: o.canUsage });
  const projects = useQuery(orgProjectsQuery(org, true));
  const ready = o.canUsage && (o.period !== "all" || !span.isPending);
  const setSearch = (next: OrgAnalyticsSearch) => void navigate({ to: ".", search: { ...search, ...next }, replace: true });
  const period: PeriodSearch = {
    ...(search.period ? { period: search.period } : {}),
    ...(search.from ? { from: search.from } : {}),
    ...(search.to ? { to: search.to } : {}),
  };
  const kept = { ...period, ...(search.by ? { by: search.by } : {}) };
  const goTo = (next: string) =>
    void navigate(
      next === "overview"
        ? { to: "/orgs/$org/analytics", params: { org }, search: kept }
        : { to: "/orgs/$org/analytics/$view", params: { org, view: next }, search: kept },
    );
  const tabs = o.canUsage ? (
    <Tabs variant="pill" value={view ?? "overview"} onValueChange={goTo}>
      <Tabs.List aria-label={t("project.analytics.views", "Analytics views")}>
        <Tabs.Tab value="overview">{t("project.analytics.overview", "Overview")}</Tabs.Tab>
        {ORG_VIEWS.map((v) => (
          <Tabs.Tab key={v} value={v}>
            {viewTitle(v, DIM[v], o)}
          </Tabs.Tab>
        ))}
      </Tabs.List>
    </Tabs>
  ) : undefined;

  return (
    <>
      <OrgHeader
        org={org}
        page={t("orgHome.analytics", "Analytics")}
        {...(tabs ? { tabs } : {})}
        actions={
          <>
            <PeriodPicker {...o.chosen} days={(id) => presetDays(id, new Date(), span.data?.first_day)} onChange={setSearch} />
            <Share compact org={org} target={{ kind: "analytics", from: o.chosen.from, to: o.chosen.to, costs: o.showCost }} />
          </>
        }
      />
      <AppFrame.Body padding="page">
        <div className="flex flex-col">
          {!o.canUsage ? (
            <Empty icon={icons.usage} title={t("orgHome.noUsage", "You can't see this organization's usage")} description={needs("usage.org.view")} />
          ) : view === "reliability" ? (
            <Reliability o={o} />
          ) : view === "efficiency" ? (
            <Efficiency o={o} />
          ) : view === "breakdown" ? (
            <Late quiet failed={<MissingPart />}>
              <OrgUsageBreakdown
                o={o}
                {...(search.metric ? { initial: search.metric } : {})}
                org={org}
                from={o.from}
                to={o.to}
                by={by}
                onByChange={(b) => setSearch({ by: b })}
                projects={projects.data ?? (projects.isError ? [] : undefined)}
                showCost={o.showCost}
                ready={ready}
              />
            </Late>
          ) : view && DIM[view] ? (
            <DimensionView key={view} o={o} dim={DIM[view]} metric={search.metric} />
          ) : (
            <ControlRoom o={o} {...(search.metric ? { initial: search.metric } : {})} />
          )}
        </div>
      </AppFrame.Body>
    </>
  );
}
