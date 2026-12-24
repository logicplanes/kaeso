import { useQuery } from "@tanstack/react-query";
import { ShareBar } from "@logicplanes/kaeso-ui";
import { orgProjectsQuery } from "~/api/queries/projects";
import { monthByProjectQuery } from "~/api/queries/usage";
import { utcDay } from "~/format/period";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { useProjectColors } from "~/kaeso/project-picture";

const REFRESH = 30_000;
const NAMED = 2;
const ENTRIES = NAMED + 1;

/** `projects` is how many the organization has: the legend holds room for no more. */
export function CostByProject({ org, projects: count }: { org: string; projects: number }) {
  const byProject = useQuery({ ...monthByProjectQuery(org, utcDay(new Date())), refetchInterval: REFRESH });
  const projects = useQuery(orgProjectsQuery(org, true));
  const money = useOrgMoney(org);
  const colors = useProjectColors(org);
  const rows = [...(byProject.data ?? [])].filter((r) => Number(r.converted_cost ?? 0) > 0).sort((a, b) => Number(b.converted_cost) - Number(a.converted_cost));
  // One name more than fits is a name too: only from two on do the rest stand together.
  const named = rows.length > NAMED + 1 ? NAMED : rows.length;
  const others = rows.slice(named).reduce((a, r) => a + Number(r.converted_cost), 0);
  const slices = [
    ...rows
      .slice(0, named)
      .map((r) => ({ id: r.key, label: projects.data?.find((p) => p.id === r.key)?.name ?? r.key, value: Number(r.converted_cost), color: colors.get(r.key) })),
    ...(others > 0 ? [{ id: "others", label: t("kaeso.home.otherProjects", "Others"), value: others, color: "var(--k-text-tertiary)" }] : []),
  ];
  if (byProject.isLoadingError || (byProject.data && !slices.length)) return null;
  return (
    <ShareBar
      aria-label={t("kaeso.overview.costByProject", "Cost by project")}
      entries={Math.min(ENTRIES, count)}
      names={(projects.data ?? []).filter((p) => !p.archived_at).map((p) => p.name)}
      loading={byProject.isPending}
      slices={slices}
      formatValue={(v) => money.period(v.toFixed(6))}
    />
  );
}
