import { useState } from "react";
import { Button, Dialog, Field, Input, Radio, RadioGroup } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { fieldError } from "~/api/field-error";
import { groupsKey } from "~/api/queries/groups";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { useEdited } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { toast } from "~/shell/toast";

type Kind = "manual" | "sso";

export function CreateGroupDialog({ org, onClose, onCreated }: { org: string; onClose: () => void; onCreated: (id: string) => void }) {
  const [name, setName] = useState("");
  const [kind, setKind] = useState<Kind>("manual");
  const [external, setExternal] = useState("");
  const unsaved = useEdited([name, external]);
  const create = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/groups", {
          params: { path: { org } },
          body: { name: name.trim(), ...(kind === "sso" ? { external_id: external.trim() } : {}) },
        }),
      ),
    invalidates: [groupsKey(org)],
    onSuccess: (g) => {
      toast.success(t("org.groups.createdToast", "{name} added", { name: g.name }));
      onCreated(g.id);
    },
  });
  const missing = !name.trim()
    ? t("org.groups.nameIt", "Give the group a name")
    : kind === "sso" && !external.trim()
      ? t("org.groups.idIt", "Enter the group's identity provider id")
      : undefined;
  const submit = () => !missing && create.mutate();
  return (
    <Dialog
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      busy={create.isPending}
      size="sm"
      title={t("org.groups.create", "Create group")}
      onSubmit={submit}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button variant="primary" disabled={!!missing} {...(missing ? { disabledReason: missing } : {})} loading={create.isPending} onClick={submit}>
            {t("org.groups.createGroup", "Create group")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        <Input
          label={common.name()}
          placeholder={t("org.groups.namePlaceholder", "Platform team")}
          value={name}
          onChange={(e) => setName(e.target.value)}
          error={fieldError(create.error, "name")}
          maxLength={256}
          autoFocus
        />
        <Field label={t("org.groups.whoSets", "Who sets its members")}>
          <RadioGroup aria-label={t("org.groups.whoSets", "Who sets its members")} value={kind} onValueChange={(v) => setKind(v as Kind)}>
            <Radio value="manual" label={t("org.groups.byHand", "You, by hand")} />
            <Radio
              value="sso"
              label={t("org.groups.bySignIns", "Sign-ins")}
              description={t("org.groups.bySignInsHint", "From the group claim of your identity provider.")}
            />
          </RadioGroup>
        </Field>
        {kind === "sso" && (
          <Input
            label={t("org.groups.externalId", "Identity provider id")}
            description={t("org.groups.externalIdHint", "The value the group claim carries for this group.")}
            placeholder={t("org.groups.externalIdPlaceholder", "platform-team")}
            value={external}
            onChange={(e) => setExternal(e.target.value)}
            error={fieldError(create.error, "external_id")}
            maxLength={256}
          />
        )}
      </div>
    </Dialog>
  );
}
