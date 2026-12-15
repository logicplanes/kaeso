import { useQuery } from "@tanstack/react-query";
import { AppSidebarMeter } from "@logicplanes/kaeso-ui";
import { dateFormatter, formatPercent } from "@logicplanes/kaeso-ui/format";
import { limitsQuery, monthSpendBudget } from "~/api/queries/limits";
import { orgLimitsQuery } from "~/api/queries/org-limits";
import { useProjectRights } from "~/auth/rights";
import { useOrgRights } from "~/auth/session";
import { locale, t } from "~/i18n";
import { limitUse } from "~/format/limit-use";
import { projectPath } from "./pages";

interface Budget {
  kind: string;
  amount: string;
  used?: string | null | undefined;
  currency?: string | null | undefined;
  window_start: string;
}

export function SpendMeter({ org, project }: { org: string; project?: string | undefined }) {
  return project ? <ProjectMeter org={org} project={project} /> : <OrgMeter org={org} />;
}

function ProjectMeter({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const allowed = rights.has("limits.view") && rights.has("costs.view");
  const limits = useQuery({ ...limitsQuery(org, project, { level: "project" }), enabled: allowed });
  const budget = allowed ? monthSpendBudget(limits.data) : undefined;
  return budget ? <BudgetRow budget={budget} href={`${projectPath(org, project)}/limits`} /> : null;
}

function OrgMeter({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const allowed = rights.has("org.limits.view") && rights.has("costs.org.view");
  const limits = useQuery({ ...orgLimitsQuery(org), enabled: allowed });
  const budget = allowed ? monthSpendBudget(limits.data) : undefined;
  return budget ? <BudgetRow budget={budget} href={`/settings/orgs/${org}/limits`} /> : null;
}

function BudgetRow({ budget, href }: { budget: Budget; href: string }) {
  const share = Number(budget.used ?? "0") / Number(budget.amount);
  const month = dateFormatter({ month: "long", timeZone: "UTC" }, locale())(new Date(budget.window_start));
  const percent = formatPercent(share, 0);
  const used = limitUse(budget, (v) => t("shell.budget.usedOf", "{used} of {amount}", v)).exact;
  return (
    <AppSidebarMeter
      value={share}
      label={t("shell.budget.month", "{month} budget", { month })}
      valueLabel={percent}
      valueText={t("shell.budget.spoken", "{percent}, {used}", { percent, used })}
      href={href}
    />
  );
}
