import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Badge, Button, DialogScope, Empty, Link, List, icons } from "@logicplanes/kaeso-ui";
import { formatNumber, formatRelative } from "@logicplanes/kaeso-ui/format";
import { datasetsQuery } from "~/api/queries/datasets";
import { evalsQuery } from "~/api/queries/evals";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { patchSearch, type SearchPatch } from "~/search";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { EvalSheet } from "./eval-sheet";
import { NewEvalDialog } from "./new-eval-dialog";
import { progress, stateLabel, stateTone } from "./text";

export type EvalsSearch = { eval?: string; add?: boolean; dataset?: string };

export const evalsSearch = (s: Record<string, unknown>): EvalsSearch => ({
  ...(typeof s.eval === "string" ? { eval: s.eval } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
  ...(typeof s.dataset === "string" ? { dataset: s.dataset } : {}),
});

export function EvalsPage({ org, project, search }: { org: string; project: string; search: EvalsSearch }) {
  const navigate = useNavigate();
  const needs = useNeedsRight(org, project);
  const rights = useProjectRights(org, project);
  const evals = useQuery(evalsQuery(org, project));
  const datasets = useQuery(datasetsQuery(org, project));
  const canRun = rights.has("evals.run");
  const [adding, setAdding] = useState(!!search.add && canRun);
  const reason = canRun ? undefined : needs("evals.run");
  usePageCreateAction({ label: t("project.evals.add", "New eval"), run: () => setAdding(true), disabledReason: reason });

  const setSearch = (patch: SearchPatch<EvalsSearch>) => {
    void navigate({
      to: "/orgs/$org/projects/$project/evals",
      params: { org, project },
      search: patchSearch(search, patch, ["add", "dataset"]),
      replace: true,
    });
  };
  const datasetName = (id: string) => datasets.data?.find((d) => d.id === id)?.name ?? id;
  const items = (evals.data ?? []).map((e) => {
    const { ended, total } = progress(e);
    return {
      id: e.id,
      textValue: e.name,
      title: e.name,
      subtitle: t("project.evals.listSubtitle", "{dataset} · {models}", {
        dataset: datasetName(e.dataset_id),
        models: e.candidates.map((c) => (c.prompt ? `${c.model} + ${c.prompt.name}` : c.model)).join(", "),
      }),
      meta: (
        <span className="flex flex-wrap items-center justify-end gap-8">
          <Badge tone={stateTone(e.state)}>{stateLabel(e.state)}</Badge>
          <Badge>{t("project.evals.calls", "{ended} of {total}", { ended: formatNumber(ended), total: formatNumber(total) })}</Badge>
        </span>
      ),
      date: formatRelative(e.created_at),
    };
  });
  const addButton = (size?: "sm") => (
    <Button
      {...(size ? { size } : {})}
      variant="primary"
      leadingIcon={icons.add}
      disabled={!canRun}
      {...(reason ? { disabledReason: reason } : {})}
      onClick={() => setAdding(true)}
    >
      {t("project.evals.add", "New eval")}
    </Button>
  );
  const bare = evals.isSuccess && items.length === 0;
  return (
    <>
      <ProjectHeader org={org} project={project} page={t("project.evals.title", "Evals")} path="evals" actions={bare ? undefined : addButton("sm")} />
      <AppFrame.Body padding="list">
        {evals.isPending ? (
          <List aria-label={t("project.evals.title", "Evals")} items={[]} loading />
        ) : evals.isError ? (
          <LoadFailed query={evals} title={t("project.evals.listFailed", "The evals couldn't load")} size="md" />
        ) : items.length === 0 ? (
          <Empty
            icon={icons.chart}
            title={t("project.evals.none", "No evals yet")}
            description={t("project.evals.noneHint", "Send a dataset to models and prompt versions, and compare how their replies score.")}
            actions={
              <>
                {addButton()}
                <Link variant="action" href={docsPage("/console/evals")} external>
                  {t("project.evals.readAbout", "Read about evals")}
                </Link>
              </>
            }
          />
        ) : (
          <List aria-label={t("project.evals.title", "Evals")} items={items} onOpen={(item) => setSearch({ eval: item.id })} />
        )}
      </AppFrame.Body>
      <EvalSheet org={org} project={project} evalId={search.eval} onClose={() => setSearch({ eval: undefined })} />
      <DialogScope open={adding}>
        <NewEvalDialog
          org={org}
          project={project}
          dataset={search.dataset}
          open={adding}
          onClose={(created) => {
            setAdding(false);
            setSearch(created ? { eval: created } : {});
          }}
        />
      </DialogScope>
    </>
  );
}
