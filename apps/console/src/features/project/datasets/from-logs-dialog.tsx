import { useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Banner, Button, Dialog, Input, Select, Skeleton } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import type { FromLogsAdded } from "~/api/generated/types";
import { datasetsKey, datasetsQuery } from "~/api/queries/datasets";
import { type LogFilters, logsParams } from "~/api/queries/logs";
import { useApiMutation } from "~/auth/mutation";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";
import { useEdited } from "~/kaeso/unsaved";

const NEW = "new";

/** What was left out, one clause per reason, for the toast's second line. */
export function leftOut(r: FromLogsAdded): string | undefined {
  const parts = [
    r.no_content > 0 && t("project.datasets.leftNoContent", "{count} without logged content", { count: r.no_content }),
    r.not_text > 0 &&
      t("project.datasets.leftNotText", "{count, plural, one {# that generates no text} other {# that generate no text}}", { count: r.not_text }),
    r.unwritable > 0 && t("project.datasets.leftUnwritable", "{count} Chat Completions can't hold", { count: r.unwritable }),
    r.too_large > 0 && t("project.datasets.leftTooLarge", "{count} larger than 256 KiB", { count: r.too_large }),
    r.not_found > 0 && t("project.datasets.leftNotFound", "{count} not in the log", { count: r.not_found }),
  ].filter((p): p is string => !!p);
  if (r.capped) parts.unshift(t("project.datasets.capped", "Only the newest 1,000 requests were copied"));
  return parts.length ? t("project.datasets.leftOut", "Left out: {list}", { list: parts.join(t("project.datasets.leftOutSeparator", "; ")) }) : undefined;
}

/** Copies one logged request, or every one the log's filters keep, into a dataset. */
export function FromLogsDialog({
  org,
  project,
  requestId,
  filters,
  open,
  onClose,
}: {
  org: string;
  project: string;
  requestId?: string | undefined;
  filters?: LogFilters | undefined;
  open: boolean;
  onClose: () => void;
}) {
  const datasets = useQuery(datasetsQuery(org, project));
  const active = (datasets.data ?? []).filter((d) => !d.archived_at).sort((a, b) => a.name.localeCompare(b.name));
  const [picked, setPicked] = useState<string | undefined>(undefined);
  const [name, setName] = useState("");
  const unsaved = useEdited([picked, name]);
  const target = picked ?? active[0]?.id ?? NEW;
  const created = useRef<string | undefined>(undefined);
  const copy = useApiMutation({
    mutationFn: async () => {
      if (target === NEW && !created.current)
        created.current = data(
          await api.POST("/platform/v1/orgs/{org}/projects/{project}/datasets", {
            params: { path: { org, project } },
            body: { name: name.trim() },
          }),
        ).id;
      const dataset = target === NEW ? (created.current as string) : target;
      return data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/datasets/{dataset}/items/from-logs", {
          params: { path: { org, project, dataset }, query: requestId ? {} : logsParams(filters ?? {}) },
          body: requestId ? { request_ids: [requestId] } : {},
        }),
      );
    },
    invalidates: [datasetsKey(org, project)],
    onSuccess: (r) => {
      const description = leftOut(r);
      toast(t("project.datasets.copied", "{count, plural, one {# item added} other {# items added}}", { count: r.added }), description ? { description } : {});
      onClose();
    },
  });
  const reason = target === NEW && !name.trim() ? t("project.datasets.giveName", "Give it a name") : undefined;
  return (
    <Dialog
      open={open}
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      busy={copy.isPending}
      title={requestId ? t("project.datasets.fromLog", "Add to a dataset") : t("project.datasets.fromLogs", "Add these requests to a dataset")}
      description={
        requestId
          ? t("project.datasets.fromLogHint", "Copies the request as an item, and its reply's text as what a good reply holds.")
          : t("project.datasets.fromLogsHint", "Copies up to the newest 1,000 requests these filters keep, each reply's text as expected.")
      }
      onSubmit={() => !reason && copy.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!!reason} {...(reason ? { disabledReason: reason } : {})} loading={copy.isPending} onClick={() => copy.mutate()}>
            {t("project.datasets.addTo", "Add to dataset")}
          </Button>
        </>
      }
    >
      {datasets.isPending ? (
        <Skeleton announce shape="fields" />
      ) : datasets.isError ? (
        <LoadFailed size="compact" query={datasets} title={t("project.datasets.listFailed", "The datasets couldn't load")} />
      ) : (
        <div className="flex flex-col gap-16">
          <Select
            fullWidth
            label={t("project.datasets.one", "Dataset")}
            options={[...active.map((d) => ({ value: d.id, label: d.name })), { value: NEW, label: t("project.datasets.newOne", "A new dataset") }]}
            value={target}
            onValueChange={(v) => setPicked(v)}
          />
          {target === NEW && (
            <Input
              label={common.name()}
              value={name}
              onChange={(e) => setName(e.target.value)}
              error={fieldError(copy.error, "name")}
              maxLength={100}
              autoFocus
            />
          )}
          {copy.error && !fieldError(copy.error, "name") && <Banner tone="danger">{copy.error.message}</Banner>}
        </div>
      )}
    </Dialog>
  );
}
