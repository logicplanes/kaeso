import { useState } from "react";
import { Button, Dialog } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { CreatedKey_KeyView, KeyProvisionView } from "~/api/generated/types";
import { projectKeyProvisionsKey } from "~/api/queries/key-provisions";
import { useApiMutation } from "~/auth/mutation";
import { t } from "~/i18n";
import { useKeyReveal } from "./create-key-flow";

export function ClaimDialog({ provision: p, open, onClose }: { provision: KeyProvisionView; open: boolean; onClose: () => void }) {
  const [created, setCreated] = useState<{ key: CreatedKey_KeyView; models: string[] } | null>(null);
  const reveal = useKeyReveal(p.org_id, p.project_id, created, onClose, {
    title: t("kaeso.keyProvisions.claimedTitle", "Key claimed"),
    description: t("kaeso.createKey.createdHint", "Copy the key now: it's shown once, and Kaeso keeps only a hash of it."),
  });
  const claim = useApiMutation({
    mutationFn: async () =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/key-provisions/{provision}/claim", {
          params: { path: { org: p.org_id, project: p.project_id, provision: p.id } },
        }),
      ),
    invalidates: [
      ["me", "key-provisions"],
      ["me", "keys"],
      ["orgs", p.org_id, "projects", p.project_id, "keys"],
      projectKeyProvisionsKey(p.org_id, p.project_id),
    ],
    onSuccess: (key) => setCreated({ key, models: p.models ?? [] }),
  });
  return (
    <>
      <Dialog
        open={open}
        onOpenChange={(o) => !o && !claim.isPending && (created ? reveal.done() : onClose())}
        size={reveal.result?.size ?? "md"}
        title={reveal.result?.title ?? t("kaeso.keyProvisions.claimTitle", "Claim {name}", { name: p.name })}
        description={
          reveal.result?.description ??
          t("kaeso.keyProvisions.claimHint", "{issuer} set this key up for you; claiming creates it and shows its secret once.", {
            issuer: p.provisioned_by.name,
          })
        }
        footer={
          reveal.result?.footer ?? (
            <>
              <Button disabled={claim.isPending} onClick={onClose}>
                {t("common.cancel", "Cancel")}
              </Button>
              <Button variant="primary" loading={claim.isPending} onClick={() => claim.mutate()}>
                {t("kaeso.keyProvisions.claim", "Claim key")}
              </Button>
            </>
          )
        }
      >
        {reveal.result?.content}
      </Dialog>
      {reveal.confirm}
    </>
  );
}
