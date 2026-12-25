import { AlertDialog } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import type { AliasView } from "~/api/generated/types";
import { projectCatalogue } from "~/api/queries/invalidation";
import { aliasQuery } from "~/api/queries/models";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";
import { CodeText } from "~/kaeso/code-text";

export function DeleteAliasDialog({
  org,
  project,
  alias,
  unreadable = false,
  open,
  onOpenChange,
  onDeleted,
}: {
  org: string;
  project: string;
  alias: Pick<AliasView, "id" | "name"> & Partial<Pick<AliasView, "spelled_like" | "shadows_model">>;
  unreadable?: boolean | undefined;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onDeleted?: (() => void) | undefined;
}) {
  const [other, ...rest] = alias.spelled_like ?? [];
  const more = rest.length > 0;
  const startsWith = (key: readonly unknown[], prefix: readonly unknown[]) => prefix.every((part, i) => key[i] === part);
  const gone = aliasQuery(org, project, alias.id).queryKey;
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/aliases/{alias}", { params: { path: { org, project, alias: alias.id } } });
    },
    invalidates: [({ queryKey }) => projectCatalogue(org, project).some((k) => startsWith(queryKey, k)) && !startsWith(queryKey, gone)],
    onSuccess: () => {
      toast(t("models.alias.deleted", "Alias {name} deleted", { name: alias.name }));
      onOpenChange(false);
      onDeleted?.();
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("models.alias.deleteTitle", "Delete the alias {name}?", { name: alias.name })}
      description={
        unreadable ? (
          t("models.alias.deleteUnreadable", "Its route is gone for good; the name then reaches a model of the same name or is refused.")
        ) : other !== undefined && !more && !alias.shadows_model ? (
          <CodeText text={t("models.alias.deleteReaches", "Requests for this name then reach `{other}`, which differs only in case, `_` or `-`.", { other })} />
        ) : (
          t("models.alias.deleteHint", "Requests that send this name are refused, unless a model has the same name.")
        )
      }
      confirmLabel={t("models.alias.delete", "Delete alias")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
