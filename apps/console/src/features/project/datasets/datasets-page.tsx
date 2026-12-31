import { useMemo, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Badge, Button, DialogScope, Empty, Link, List, Text, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { datasetsQuery } from "~/api/queries/datasets";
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

export type DatasetsSearch = { tab?: "datasets"; dataset?: string; scope?: "archived" | "all"; add?: boolean };

export const itemCount = (n: number) => t("project.datasets.items", "{count, plural, one {# item} other {# items}}", { count: n });

// The Datasets tab of the Evals page; drawn alone, with its own title, for someone who may see datasets but not evals.
export function DatasetsPage({ org, project, search, tabs }: { org: string; project: string; search: DatasetsSearch; tabs?: ReactNode }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const scope = search.scope ?? "active";
  const datasets = useQuery(datasetsQuery(org, project));
  const canAdd = rights.has("datasets.manage");
  const [adding, setAdding] = useState(!!search.add && canAdd);
  usePageCreateAction(canAdd ? { label: t("project.datasets.create", "Create dataset"), run: () => setAdding(true) } : null);

  const setSearch = (patch: SearchPatch<DatasetsSearch>) => {
    void navigate({
      to: "/orgs/$org/projects/$project/evals",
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
    meta:
      d.item_count === 0 ? (
        <Badge tone="warning">{itemCount(0)}</Badge>
      ) : (
        <Text variant="small" tone="secondary" tabular>
          {itemCount(d.item_count)}
        </Text>
      ),
    date: formatRelative(d.updated_at),
  }));

  // Not even an archived one, so there is nothing to choose between.
  const nothing = datasets.data?.length === 0;
  const bare = nothing || (datasets.isSuccess && list.length === 0 && scope !== "archived");
  const addButton = canAdd ? (
    <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
      {t("project.datasets.create", "Create dataset")}
    </Button>
  ) : null;
  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={tabs ? t("project.evals.title", "Evals") : t("project.datasets.title", "Datasets")}
        path="evals"
        tabs={tabs}
        actions={bare ? undefined : addButton}
      />
      {/* The bar over the list goes with it, so the empty page is a new one and nothing moves up. */}
      <AppFrame.Body
        key={String(nothing)}
        padding="list"
        top={
          !nothing && (
            <Toolbar
              tabs={
                <ScopeTabs
                  nested={!!tabs}
                  label={t("project.datasets.title", "Datasets")}
                  value={scope}
                  onChange={(v) => setSearch({ scope: v === "active" ? undefined : v })}
                />
              }
            />
          )
        }
      >
        {datasets.isError ? (
          <LoadFailed query={datasets} title={t("project.datasets.listFailed", "The datasets couldn't load")} size="md" />
        ) : (
          <List
            aria-label={t("project.datasets.title", "Datasets")}
            items={items}
            loading={datasets.isPending}
            activeRowId={search.dataset}
            onOpen={(item) => setSearch({ dataset: item.id })}
            ghost={{ meta: 1 }}
            empty={
              scope === "archived" && !nothing ? (
                <Empty
                  icon={icons.evals}
                  title={t("project.datasets.noneArchived", "No archived datasets")}
                  description={t("project.datasets.noneArchivedHint", "Archived datasets stay here, unchanged, for the evals that ran on them.")}
                />
              ) : (
                <Empty
                  icon={icons.evals}
                  title={t("project.datasets.none", "No datasets yet")}
                  description={t("project.datasets.noneHint", "Collect test requests with what a good reply holds, then run evals on them.")}
                  actions={
                    <>
                      {addButton}
                      <Link variant="action" href={docsPage("/console/datasets")} external>
                        {t("project.datasets.readAbout", "Read about datasets")}
                      </Link>
                    </>
                  }
                />
              )
            }
          />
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
