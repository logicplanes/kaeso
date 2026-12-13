import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button, Dialog, DialogScope, List, Section, Text } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { CreatedKey_KeyView, KeyProvisionView } from "~/api/generated/types";
import { myKeyProvisionsQuery, projectKeyProvisionsKey, projectKeyProvisionsQuery } from "~/api/queries/key-provisions";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { useSession } from "~/auth/session";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import { useKeyReveal } from "./create-key-flow";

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
            <Button
              size="sm"
              onClick={() => {
                setClaiming(p);
                setOpen(true);
              }}
            >
              {t("kaeso.keyProvisions.claim", "Claim key")}
            </Button>
          ),
        }))}
      />
      <DialogScope open={open}>{claiming && <ClaimDialog provision={claiming} open={open} onClose={() => setOpen(false)} />}</DialogScope>
    </Section>
  );
}

function ClaimDialog({ provision: p, open, onClose }: { provision: KeyProvisionView; open: boolean; onClose: () => void }) {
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
            <Button size="sm" loading={revoke.isPending && revoke.variables?.id === p.id} onClick={() => revoke.mutate(p)}>
              {t("kaeso.keyProvisions.revoke", "Revoke")}
            </Button>
          ),
        }))}
      />
    </Section>
  );
}
