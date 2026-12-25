import { useQuery } from "@tanstack/react-query";
import { ShareBar } from "@logicplanes/kaeso-ui";
import type { UsageRow } from "~/api/generated/types";
import { orgProjectsQuery } from "~/api/queries/projects";
import { t } from "~/i18n";
import { useOrgMoney } from "~/kaeso/org-money";
import { useProjectColors } from "~/kaeso/project-picture";

const NAMED = 2;
const ENTRIES = NAMED + 1;

/** `spenders` are the projects with spend this month, archived ones too, as the month's figure counts them; undefined until known. */
export function CostByProject({ org, spenders }: { org: string; spenders: UsageRow[] | undefined }) {
  const projects = useQuery(orgProjectsQuery(org, true));
  const money = useOrgMoney(org);
  const colors = useProjectColors(org);
  const nameOf = (id: string) => projects.data?.find((p) => p.id === id)?.name ?? id;
  const rows = [...(spenders ?? [])].sort((a, b) => Number(b.converted_cost) - Number(a.converted_cost));
  // One name more than fits is a name too: only from two on do the rest stand together.
  const named = rows.length > ENTRIES ? NAMED : rows.length;
  const others = rows.slice(named).reduce((a, r) => a + Number(r.converted_cost), 0);
  const slices = [
    ...rows.slice(0, named).map((r) => ({ id: r.key, label: nameOf(r.key), value: Number(r.converted_cost), color: colors.get(r.key) })),
    ...(others > 0 ? [{ id: "others", label: t("kaeso.home.otherProjects", "Others"), value: others, color: "var(--k-text-tertiary)" }] : []),
  ];
  return (
    <ShareBar
      aria-label={t("kaeso.overview.costByProject", "Cost by project")}
      entries={spenders ? slices.length : ENTRIES}
      names={spenders ? rows.map((r) => nameOf(r.key)) : projects.data?.map((p) => p.name)}
      loading={!spenders}
      slices={slices}
      formatValue={(v) => money.period(v.toFixed(6))}
    />
  );
}
