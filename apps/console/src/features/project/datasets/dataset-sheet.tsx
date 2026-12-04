import { useRef, useState } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { Banner, Button, DialogScope, Empty, KeyValue, Link, List, Section, Sheet, Skeleton, Text, icons } from "@logicplanes/kaeso-ui";
import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import { saveExport } from "~/api/download";
import { isApiError } from "~/api/errors";
import { toastApiError } from "~/api/toast-error";
import type { DatasetItemView, DatasetView } from "~/api/generated/types";
import { datasetItemsQuery, datasetPath, datasetQuery } from "~/api/queries/datasets";
import { useNeedsRight } from "~/auth/needs-right";
import { useProjectRights } from "~/auth/rights";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";
import { AddItemDialog, ArchiveDatasetDialog, EditDatasetDialog, ItemDialog, UploadDialog } from "./dataset-dialogs";
import { itemCount } from "./datasets-page";
import { expectedText, itemTitle } from "./text";

export function DatasetSheet({ org, project, datasetId, onClose }: { org: string; project: string; datasetId: string | undefined; onClose: () => void }) {
  const dataset = useQuery({ ...datasetQuery(org, project, datasetId ?? ""), enabled: !!datasetId });
  return (
    <Sheet open={!!datasetId} onOpenChange={(o) => !o && onClose()} modal={false} size="md" title={dataset.data?.name ?? t("project.datasets.one", "Dataset")}>
      {datasetId && <DatasetBody key={datasetId} org={org} project={project} datasetId={datasetId} onClose={onClose} />}
    </Sheet>
  );
}

type Open = "edit" | "add" | "upload" | "archive" | { item: DatasetItemView } | undefined;

function DatasetBody({ org, project, datasetId, onClose }: { org: string; project: string; datasetId: string; onClose: () => void }) {
  const needs = useNeedsRight(org, project);
  const rights = useProjectRights(org, project);
  const dataset = useQuery(datasetQuery(org, project, datasetId));
  const [open, setOpen] = useState<Open>(undefined);

  if (dataset.isPending) return <Skeleton announce shape="fields" />;
  if (dataset.isError) {
    return isApiError(dataset.error) && dataset.error.type === "not_found" ? (
      <Empty
        size="md"
        icon={icons.success}
        title={t("project.datasets.notFound", "This dataset doesn't exist or was removed.")}
        actions={<Button onClick={onClose}>{t("project.datasets.back", "Back to datasets")}</Button>}
      />
    ) : (
      <LoadFailed size="md" query={dataset} title={t("project.datasets.loadFailed", "Couldn't load this dataset.")} />
    );
  }
  const d = dataset.data;
  const archived = !!d.archived_at;
  const canManage = rights.has("datasets.manage") && !archived;
  const reason = archived ? t("project.datasets.archivedReadOnly", "Archived datasets can't change") : canManage ? undefined : needs("datasets.manage");
  const item = typeof open === "object" ? open.item : undefined;

  return (
    <div className="flex flex-col gap-24">
      {archived && d.archived_at && (
        <Banner tone="neutral">
          {t("project.datasets.archivedOn", "Archived {date}. Its items stay but can't change.", { date: formatDate(d.archived_at) })}
        </Banner>
      )}
      <KeyValue
        items={[
          { label: common.name(), value: d.name, wrap: true },
          {
            label: t("project.datasets.description", "Description"),
            value: d.description || t("project.datasets.noDescription", "No description"),
            wrap: true,
          },
          { label: t("project.datasets.id", "Id"), value: d.id, mono: true, copy: d.id },
          { label: t("project.datasets.size", "Items"), value: itemCount(d.item_count) },
          { label: t("project.datasets.changed", "Changed"), value: formatRelative(d.updated_at) },
        ]}
      />
      <div className="flex flex-wrap gap-8">
        <Button size="sm" leadingIcon={icons.edit} disabled={!canManage} {...(reason ? { disabledReason: reason } : {})} onClick={() => setOpen("edit")}>
          {common.edit()}
        </Button>
        <Export org={org} project={project} dataset={d} />
        {rights.has("evals.run") && !archived && d.item_count > 0 && (
          <Link variant="action" href={`/orgs/${org}/projects/${project}/evals?add=true&dataset=${d.id}`}>
            {t("project.datasets.runEval", "Run an eval")}
          </Link>
        )}
      </div>
      <Items
        org={org}
        project={project}
        dataset={d}
        reason={reason}
        onOpen={(i) => setOpen({ item: i })}
        onAdd={() => setOpen("add")}
        onUpload={() => setOpen("upload")}
      />
      {!archived && (
        <div>
          <Button
            variant="danger"
            leadingIcon={icons.delete}
            disabled={!canManage}
            {...(reason ? { disabledReason: reason } : {})}
            onClick={() => setOpen("archive")}
          >
            {t("project.datasets.archive", "Archive dataset")}
          </Button>
        </div>
      )}
      <DialogScope open={open === "edit"}>
        <EditDatasetDialog org={org} project={project} dataset={d} open={open === "edit"} onClose={() => setOpen(undefined)} />
      </DialogScope>
      <DialogScope open={open === "add"}>
        <AddItemDialog org={org} project={project} dataset={d} open={open === "add"} onClose={() => setOpen(undefined)} />
      </DialogScope>
      <DialogScope open={open === "upload"}>
        <UploadDialog org={org} project={project} dataset={d} open={open === "upload"} onClose={() => setOpen(undefined)} />
      </DialogScope>
      <DialogScope open={open === "archive"}>
        <ArchiveDatasetDialog org={org} project={project} dataset={d} open={open === "archive"} onClose={() => setOpen(undefined)} />
      </DialogScope>
      <DialogScope open={!!item}>
        {item && (
          <ItemDialog
            key={item.id}
            org={org}
            project={project}
            dataset={d}
            item={item}
            canManage={canManage}
            reason={reason}
            open={!!item}
            onClose={() => setOpen(undefined)}
          />
        )}
      </DialogScope>
    </div>
  );
}

function Items({
  org,
  project,
  dataset,
  reason,
  onOpen,
  onAdd,
  onUpload,
}: {
  org: string;
  project: string;
  dataset: DatasetView;
  reason: string | undefined;
  onOpen: (item: DatasetItemView) => void;
  onAdd: () => void;
  onUpload: () => void;
}) {
  const items = useInfiniteQuery(datasetItemsQuery(org, project, dataset.id));
  const rows = items.data?.pages.flatMap((p) => p.data) ?? [];
  const blocked = reason ? { disabled: true, disabledReason: reason } : {};
  return (
    <Section
      title={t("project.datasets.itemsTitle", "Items")}
      spacing="none"
      actions={
        <div className="flex gap-8">
          <Button size="sm" leadingIcon={icons.upload} {...blocked} onClick={onUpload}>
            {t("project.datasets.uploadButton", "Upload")}
          </Button>
          <Button size="sm" variant="primary" leadingIcon={icons.add} {...blocked} onClick={onAdd}>
            {t("project.datasets.addItem", "Add item")}
          </Button>
        </div>
      }
    >
      {items.isPending ? (
        <Skeleton announce shape="fields" />
      ) : items.isError ? (
        <LoadFailed size="sm" query={items} title={t("project.datasets.itemsFailed", "The items couldn't load")} />
      ) : rows.length === 0 ? (
        <Text tone="secondary">{t("project.datasets.noItems", "No items yet; add them here or from the request log.")}</Text>
      ) : (
        <div className="flex flex-col gap-12">
          <List
            aria-label={t("project.datasets.itemsTitle", "Items")}
            density="compact"
            items={rows.map((i) => ({
              id: i.id,
              title: itemTitle(i.input),
              subtitle: expectedText(i.expected) || t("project.datasets.nothingExpected", "Nothing expected"),
              date: formatRelative(i.created_at),
            }))}
            onOpen={(row) => {
              const found = rows.find((i) => i.id === row.id);
              if (found) onOpen(found);
            }}
          />
          {items.hasNextPage && (
            <div>
              <Button size="sm" loading={items.isFetchingNextPage} onClick={() => void items.fetchNextPage()}>
                {t("project.datasets.showMore", "Show more")}
              </Button>
            </div>
          )}
        </div>
      )}
    </Section>
  );
}

function Export({ org, project, dataset }: { org: string; project: string; dataset: DatasetView }) {
  const [busy, setBusy] = useState(false);
  const abort = useRef<AbortController | null>(null);
  const run = async () => {
    abort.current = new AbortController();
    setBusy(true);
    try {
      const path = datasetPath(org, project, dataset.id);
      const done = await saveExport(
        `${path}/export`,
        {
          name: `kaeso-dataset-${dataset.id}.jsonl`,
          description: t("project.datasets.jsonLines", "JSON Lines"),
          mime: "application/x-ndjson",
          extension: "jsonl",
        },
        { check: path, signal: abort.current.signal, onSaving: () => undefined, onProgress: () => undefined },
      );
      if (done.kind === "saved") toast(t("project.datasets.exported", "Dataset saved as {name}", { name: done.name }));
    } catch (e) {
      toastApiError(e);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Button
      size="sm"
      leadingIcon={icons.download}
      loading={busy}
      disabled={dataset.item_count === 0}
      {...(dataset.item_count === 0 ? { disabledReason: t("project.datasets.nothingToExport", "The dataset holds no items") } : {})}
      onClick={() => void run()}
    >
      {common.export()}
    </Button>
  );
}
