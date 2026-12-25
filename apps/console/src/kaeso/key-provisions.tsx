import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, DialogScope, List, Section, Text } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { KeyProvisionView } from "~/api/generated/types";
import { myKeyProvisionsQuery, projectKeyProvisionsKey, projectKeyProvisionsQuery } from "~/api/queries/key-provisions";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { useSession } from "~/auth/session";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { lazyModule } from "@logicplanes/kaeso-ui/utils";
import { Reach, onPress } from "~/shell/on-press";

const ClaimDialog = onPress(
  lazyModule(() => import("./claim-dialog"), { base: () => import.meta.url }),
  (m) => m.ClaimDialog,
);

function provisionStateLabel(p: KeyProvisionView): string {
  switch (p.state) {
    case "claimed":
      return t("kaeso.keyProvisions.claimed", "Claimed");
    case "revoked":
      return t("kaeso.keyProvisions.revoked", "Revoked");
    case "expired":
      return t("kaeso.keyProvisions.expired", "Expired");
    default:
      return t("kaeso.keyProvisions.waitsUntil", "Waits until {date}", { date: formatDate(p.expires_at) });
  }
}

export function WaitingKeys({ project }: { project?: string | undefined }) {
  const waiting = useQuery(myKeyProvisionsQuery);
  const [claiming, setClaiming] = useState<KeyProvisionView | null>(null);
  const [open, setOpen] = useState(false);
  const opening = ClaimDialog.useWaiting();
  const mine = (waiting.data ?? []).filter((p) => p.state === "pending" && (!project || p.project_id === project));
  if (mine.length === 0 && !open) return null;
  const title = t("kaeso.keyProvisions.yours", "Keys waiting for you");
  return (
    <Section title={title} description={t("kaeso.keyProvisions.yoursHint", "Claim a key to create it and see its secret once; it acts as you.")} spacing="none">
      <List
        aria-label={title}
        items={mine.map((p) => ({
          id: p.id,
          textValue: p.name,
          title: p.name,
          subtitle: project
            ? t("kaeso.keyProvisions.from", "From {name}", { name: p.provisioned_by.name })
            : t("kaeso.keyProvisions.fromIn", "From {name} in {project}", { name: p.provisioned_by.name, project: p.project_name }),
          meta: (
            <Text variant="small" tone="secondary">
              {provisionStateLabel(p)}
            </Text>
          ),
          actions: (
            <Reach opens={[ClaimDialog]}>
              <Button
                size="sm"
                loading={opening && claiming?.id === p.id}
                onClick={() => {
                  setClaiming(p);
                  setOpen(true);
                }}
              >
                {t("kaeso.keyProvisions.claim", "Claim key")}
              </Button>
            </Reach>
          ),
        }))}
      />
      <DialogScope open={open}>{claiming && <ClaimDialog provision={claiming} open={open} onClose={() => setOpen(false)} />}</DialogScope>
    </Section>
  );
}

export function ProvisionedKeys({ org, project, user }: { org: string; project: string; user?: string | undefined }) {
  const session = useSession();
  const rights = useProjectRights(org, project);
  const sees = rights.has("keys.all.view");
  const provisions = useQuery({ ...projectKeyProvisionsQuery(org, project), enabled: sees });
  const revoke = useApiMutation({
    mutationFn: async (p: KeyProvisionView) =>
      data(
        await api.POST("/platform/v1/orgs/{org}/projects/{project}/key-provisions/{provision}/revoke", {
          params: { path: { org, project, provision: p.id } },
        }),
      ),
    invalidates: [projectKeyProvisionsKey(org, project), ["me", "key-provisions"]],
    onSuccess: (p) => toast.success(t("kaeso.keyProvisions.revokedToast", "{name} can no longer be claimed", { name: p.name })),
  });
  const list = (provisions.data ?? []).filter((p) => (user ? p.user.id === user : p.user.id !== session.user.id || p.state !== "pending"));
  if (!sees || list.length === 0) return null;
  const title = t("kaeso.keyProvisions.title", "Provisioned keys");
  return (
    <Section title={title} description={t("kaeso.keyProvisions.hint", "Keys set up for members, who claim them to see the secret.")} spacing="none">
      <List
        aria-label={title}
        items={list.map((p) => ({
          id: p.id,
          textValue: p.name,
          title: p.name,
          subtitle: t("kaeso.keyProvisions.forBy", "For {member}, provisioned by {issuer}", { member: p.user.name, issuer: p.provisioned_by.name }),
          meta: (
            <Text variant="small" tone="secondary">
              {provisionStateLabel(p)}
            </Text>
          ),
          actions: p.state === "pending" && rights.has("keys.all.create") && (
            <Button size="sm" loading={revoke.isPending && revoke.variables.id === p.id} onClick={() => revoke.mutate(p)}>
              {t("kaeso.keyProvisions.revoke", "Revoke")}
            </Button>
          ),
        }))}
      />
    </Section>
  );
}
