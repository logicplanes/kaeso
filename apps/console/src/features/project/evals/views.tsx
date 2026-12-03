import { useNavigate } from "@tanstack/react-router";
import { Tabs } from "@logicplanes/kaeso-ui";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { DatasetsPage, type DatasetsSearch } from "../datasets/datasets-page";
import { EvalsPage, type EvalsSearch } from "./evals-page";

export type EvalsViewsSearch = DatasetsSearch & EvalsSearch;

const text = (v: unknown) => (typeof v === "string" ? v : undefined);
const yes = (v: unknown) => v === true || v === "true";

// The Evals page: its runs, and the datasets they run on in a tab of their own. `dataset` and `add` mean the open
// dataset and a new dataset in the Datasets tab, and the runs of one dataset and a new eval in the Runs tab.
export function EvalsViews({ org, project, search }: { org: string; project: string; search: Record<string, unknown> }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const runs = rights.has("evals.view");
  const dataset = text(search.dataset);
  const add = yes(search.add) ? { add: true } : {};
  const go = (view: string) =>
    void navigate({ to: "/orgs/$org/projects/$project/evals", params: { org, project }, search: view === "datasets" ? { tab: "datasets" } : {} });
  if (!runs || search.tab === "datasets") {
    const scope: Pick<DatasetsSearch, "scope"> = search.scope === "archived" || search.scope === "all" ? { scope: search.scope } : {};
    const tabs = runs ? <ViewTabs value="datasets" onChange={go} /> : undefined;
    return (
      <DatasetsPage
        org={org}
        project={project}
        search={{ ...(runs ? { tab: "datasets" } : {}), ...(dataset ? { dataset } : {}), ...scope, ...add }}
        tabs={tabs}
      />
    );
  }
  const run = text(search.eval);
  return (
    <EvalsPage
      org={org}
      project={project}
      search={{ ...(run ? { eval: run } : {}), ...add, ...(dataset ? { dataset } : {}) }}
      tabs={<ViewTabs value="runs" onChange={go} />}
    />
  );
}

function ViewTabs({ value, onChange }: { value: string; onChange: (view: string) => void }) {
  return (
    <Tabs variant="pill" value={value} onValueChange={onChange}>
      <Tabs.List aria-label={t("project.evals.title", "Evals")}>
        <Tabs.Tab value="runs">{t("project.evals.title", "Evals")}</Tabs.Tab>
        <Tabs.Tab value="datasets">{t("project.datasets.title", "Datasets")}</Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}
