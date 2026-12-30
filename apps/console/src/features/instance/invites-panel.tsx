import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertDialog, Button, DialogScope, Empty, List, Menu, Select, Status, Text, icons } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import type { InviteView } from "~/api/generated/types";
import { instanceInvitesQuery, instanceUserQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { useSendsEmail } from "~/auth/sends-email";
import { LoadFailed } from "~/features/org/load-failed";
import { STATE_TONE, expiresIn, invitedOn } from "~/features/org/invites-panel";
import { inviteStateLabel } from "~/format/labels";
import { t } from "~/i18n";
import type { Scope } from "~/kaeso/scope-tabs";
import { toast } from "~/shell/toast";
import { PageEmpty, PageFilters, PageWaits, RowsLoading, useNothingAtAll } from "~/shell/settings-page";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";
import { NoEmail, copyInviteLinkCommand } from "~/kaeso/no-email";

const INVITES = [["instance", "users", "invites"]];

/** The invitations to the install, which join no organization: pending ones, or every one under All. */
export function InstanceInvitesPanel() {
  const [scope, setScope] = useState<Scope>("active");
  const all = scope === "all";
  const mails = useSendsEmail();
  const invites = useQuery(instanceInvitesQuery(!all));
  const { none, unsure } = useNothingAtAll(invites, !all, instanceInvitesQuery(false));
  const [revoking, setRevoking] = useState<InviteView | null>(null);
  const [revokeOpen, setRevokeOpen] = useState(false);
  const [now] = useState(Date.now);
  const resend = useApiMutation({
    mutationFn: async (i: InviteView) => data(await api.POST("/platform/v1/instance/users/invites/{invite}/resend", { params: { path: { invite: i.id } } })),
    invalidates: INVITES,
    onSuccess: (i) => toast(t("org.invites.resent", "Invitation sent to {email} again", { email: i.email })),
  });
  const list = [...(invites.data ?? [])].sort((a, b) => b.created_at.localeCompare(a.created_at));
  const items = list.map((i) => {
    const pending = i.status === "pending";
    const expiry = pending ? expiresIn(i.expires_at, now) : null;
    return {
      id: i.id,
      textValue: i.email,
      title: i.email,
      subtitle: (
        <>
          <InvitedBy user={i.invited_by} />
          {expiry && (
            <>
              {" · "}
              {expiry.soon ? (
                <Text variant="small" tone="warning">
                  {expiry.text}
                </Text>
              ) : (
                expiry.text
              )}
            </>
          )}
        </>
      ),
      meta: !pending ? (
        <Status tone={STATE_TONE[i.status]} size="sm">
          {inviteStateLabel(i.status)}
        </Status>
      ) : undefined,
      date: invitedOn(i, mails),
      actions: pending ? (
        <Menu>
          <Menu.Trigger>
            <Button
              variant="ghost"
              icon={icons.more}
              aria-label={t("org.invites.actions", "Actions for the invitation to {email}", { email: i.email })}
              size="xs"
            />
          </Menu.Trigger>
          <Menu.Content align="end">
            {mails && (
              <Menu.Item icon={icons.mail} onClick={() => resend.mutate(i)}>
                {t("org.invites.resend", "Resend")}
              </Menu.Item>
            )}
            {!mails && (
              <Menu.Item icon={icons.copy} onClick={() => copyInviteLinkCommand(i.email)}>
                {t("org.invites.copyLinkCommand", "Copy command for the link")}
              </Menu.Item>
            )}
            <Menu.Item
              icon={icons.delete}
              variant="danger"
              onClick={() => {
                setRevoking(i);
                setRevokeOpen(true);
              }}
            >
              {t("org.invites.revoke", "Revoke")}
            </Menu.Item>
          </Menu.Content>
        </Menu>
      ) : undefined,
    };
  });

  return (
    <>
      {(invites.isPending || unsure) && <PageWaits />}
      {unsure ? (
        <RowsLoading rows={3} />
      ) : none ? (
        <PageEmpty
          icon={icons.mail}
          title={t("org.invites.noneYet", "No invitations yet")}
          description={
            mails
              ? t("org.invites.noneYetHint", "Invite people by email; each link works for 21 days.")
              : t("org.invite.whoHintNoMail", "Each invitation works for 21 days.")
          }
        />
      ) : (
        <>
          <PageFilters>
            <Select
              aria-label={t("org.invites.title", "Invitations")}
              size="sm"
              icon={icons.filter}
              value={scope}
              onValueChange={(v) => setScope(v === "all" ? "all" : "active")}
              options={[
                { value: "active", label: t("org.invites.pending", "Pending") },
                { value: "all", label: t("common.all", "All") },
              ]}
            />
          </PageFilters>
          {!mails && !!list.length && (
            <div className="mb-12">
              <NoEmail>
                {t("org.invites.noMail", "Nobody was told of these invitations. The menu of each has the command that prints its link where the gateway runs.")}
              </NoEmail>
            </div>
          )}
          <List
            density="comfortable"
            aria-label={t("org.invites.title", "Invitations")}
            items={items}
            wrapSubtitle
            loading={invites.isPending}
            ghost={invites.isPending && { meta: 1 }}
            empty={
              invites.isError ? (
                <LoadFailed query={invites} title={t("org.invites.loadFailed", "The invitations couldn't load")} size="md" />
              ) : (
                <Empty
                  size="card"
                  icon={icons.mail}
                  title={t("org.invites.nonePending", "No pending invitations")}
                  description={t("org.invites.nonePendingHint", "Accepted, revoked and expired invitations are under All.")}
                />
              )
            }
          />
        </>
      )}
      {revoking && (
        <DialogScope open={revokeOpen}>
          <RevokeDialog invite={revoking} open={revokeOpen} onOpenChange={setRevokeOpen} />
        </DialogScope>
      )}
    </>
  );
}

function InvitedBy({ user }: { user: string | null | undefined }) {
  const inviter = useQuery({ ...instanceUserQuery(user ?? ""), enabled: !!user });
  if (inviter.data) return <>{t("org.invites.by", "Invited by {name}", { name: inviter.data.name })}</>;
  return <>{t("org.invites.byInstanceAdmin", "Invited by an instance admin")}</>;
}

function RevokeDialog({ invite, open, onOpenChange }: { invite: InviteView; open: boolean; onOpenChange: (open: boolean) => void }) {
  const revoke = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/instance/users/invites/{invite}", { params: { path: { invite: invite.id } } });
    },
    invalidates: INVITES,
    onSuccess: () => {
      onOpenChange(false);
      toast(t("org.invites.revoked", "Invitation revoked"));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("org.invites.revokeConfirm", "Revoke invitation?")}
      description={tRich("org.invites.revokeHint", "The link for {email} stops working; you can invite them again.", {
        email: <Named>{invite.email}</Named>,
      })}
      confirmLabel={t("org.invites.revokeInvitation", "Revoke invitation")}
      loading={revoke.isPending}
      onConfirm={() => revoke.mutateAsync()}
    />
  );
}
