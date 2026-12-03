import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Badge, Button, DialogScope, Empty, Link, List, icons } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { datasetsQuery } from "~/api/queries/datasets";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { ScopeTabs } from "~/kaeso/scope-tabs";
import { patchSearch, type SearchPatch } from "~/search";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { NewDatasetDialog } from "./dataset-dialogs";
import { DatasetSheet } from "./dataset-sheet";

export type DatasetsSearch = { dataset?: string; scope?: "archived" | "all"; add?: boolean };

export const datasetsSearch = (s: Record<string, unknown>): DatasetsSearch => ({
  ...(typeof s.dataset === "string" ? { dataset: s.dataset } : {}),
  ...(s.scope === "archived" || s.scope === "all" ? { scope: s.scope } : {}),
  ...(s.add === true || s.add === "true" ? { add: true } : {}),
});

export const itemCount = (n: number) => t("project.datasets.items", "{count, plural, one {# item} other {# items}}", { count: n });

export function DatasetsPage({ org, project, search }: { org: string; project: string; search: DatasetsSearch }) {
  const navigate = useNavigate();
  const needs = useNeedsRight(org, project);
  const rights = useProjectRights(org, project);
  const scope = search.scope ?? "active";
  const datasets = useQuery(datasetsQuery(org, project));
  const canAdd = rights.has("datasets.manage");
  const [adding, setAdding] = useState(!!search.add && canAdd);
  const reason = canAdd ? undefined : needs("datasets.manage");
  usePageCreateAction({ label: t("project.datasets.add", "New dataset"), run: () => setAdding(true), disabledReason: reason });

  const setSearch = (patch: SearchPatch<DatasetsSearch>) => {
    void navigate({
      to: "/orgs/$org/projects/$project/datasets",
      params: { org, project },
      search: patchSearch(search, patch, ["add"]),
      replace: true,
    });
  };

  const list = useMemo(
    () =>
      [...(datasets.data ?? [])]
        .filter((d) => (scope === "active" ? !d.archived_at : scope === "archived" ? !!d.archived_at : true))
        .sort((a, b) => a.name.localeCompare(b.name)),
    [datasets.data, scope],
  );
  const items = list.map((d) => ({
    id: d.id,
    textValue: d.name,
    title: d.name,
    subtitle: d.description || t("project.datasets.noDescription", "No description"),
    meta: <Badge tone={d.item_count === 0 ? "warning" : "neutral"}>{itemCount(d.item_count)}</Badge>,
    date: formatRelative(d.updated_at),
  }));

  const bare = datasets.isSuccess && list.length === 0 && scope !== "archived";
  const addButton = (size?: "sm") => (
    <Button
      {...(size ? { size } : {})}
      variant="primary"
      leadingIcon={icons.add}
      disabled={!canAdd}
      {...(reason ? { disabledReason: reason } : {})}
      onClick={() => setAdding(true)}
    >
      {t("project.datasets.add", "New dataset")}
    </Button>
  );
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={t("project.datasets.title", "Datasets")}
        path="datasets"
        tabs={<ScopeTabs label={t("project.datasets.title", "Datasets")} value={scope} onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })} />}
        actions={bare ? undefined : addButton("sm")}
      />
      <AppFrame.Body padding="list">
        {datasets.isPending ? (
          <List aria-label={t("project.datasets.title", "Datasets")} items={[]} loading />
        ) : datasets.isError ? (
          <LoadFailed query={datasets} title={t("project.datasets.listFailed", "The datasets couldn't load")} size="md" />
        ) : list.length === 0 && scope === "archived" ? (
          <Empty size="md" title={t("project.datasets.noneArchived", "No archived datasets")} />
        ) : list.length === 0 ? (
          <Empty
            icon={icons.database}
            title={t("project.datasets.none", "No datasets yet")}
            description={t("project.datasets.noneHint", "Collect test requests with what a good reply holds, then run evals on them.")}
            actions={
              <>
                {addButton()}
                <Link variant="action" href={docsPage("/console/datasets")} external>
                  {t("project.datasets.readAbout", "Read about datasets")}
                </Link>
              </>
            }
          />
        ) : (
          <List aria-label={t("project.datasets.title", "Datasets")} items={items} onOpen={(item) => setSearch({ dataset: item.id })} />
        )}
      </AppFrame.Body>
      <DatasetSheet org={org} project={project} datasetId={search.dataset} onClose={() => setSearch({ dataset: undefined })} />
      <DialogScope open={adding}>
        <NewDatasetDialog
          org={org}
          project={project}
          open={adding}
          onClose={(created) => {
            setAdding(false);
            setSearch(created ? { dataset: created } : {});
          }}
        />
      </DialogScope>
    </>
  );
}
