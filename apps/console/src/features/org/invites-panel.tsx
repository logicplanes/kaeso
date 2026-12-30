import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertDialog, Avatar, Badge, Button, DialogScope, Empty, List, Menu, Select, SelectionAction, Status, Text, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { Scope } from "~/kaeso/scope-tabs";
import { api, data } from "~/api/client";
import type { InviteView } from "~/api/generated/types";
import { invitesQuery, orgMembersQuery } from "~/api/queries/orgs";
import { orgProjectsQuery } from "~/api/queries/projects";
import { useApiMutation } from "~/auth/mutation";
import { useSendsEmail } from "~/auth/sends-email";
import { useOrgRights } from "~/auth/session";
import { inviteStateLabel } from "~/format/labels";
import { t } from "~/i18n";
import { toast } from "~/shell/toast";
import type { InviteDraft } from "./invite-dialog";
import { LoadFailed } from "./load-failed";
import { InviteDialog } from "./member-parts";
import { useBar } from "~/shell/use-phone";
import { PageEmpty, PageFilters, PageWaits, RowsLoading, useNothingAtAll } from "~/shell/settings-page";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";
import { NoEmail, copyInviteLinkCommand } from "~/kaeso/no-email";

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
export const STATE_TONE: Record<string, "neutral" | "warning"> = {
  pending: "neutral",
  accepted: "neutral",
  expired: "warning",
  revoked: "neutral",
};

export function expiresIn(expiresAt: string, now: number): { text: string; soon: boolean } {
  const ms = Date.parse(expiresAt) - now;
  if (ms <= 0) return { text: t("org.invites.expired", "expired"), soon: true };
  const soon = ms < 2 * DAY;
  const days = Math.ceil(ms / DAY);
  if (days >= 2) return { text: t("org.invites.expiresInDays", "{count, plural, one {expires in # day} other {expires in # days}}", { count: days }), soon };
  const hours = Math.ceil(ms / HOUR);
  return { text: t("org.invites.expiresInHours", "{count, plural, one {expires in # hour} other {expires in # hours}}", { count: hours }), soon };
}

export const invitedOn = (i: InviteView, mails: boolean): string => {
  const date = formatDate(i.created_at);
  return mails ? t("org.invites.sentOn", "Sent {date}", { date }) : t("org.invites.createdOn", "Created {date}", { date });
};

export function InvitesPanel({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const mails = useSendsEmail();
  const [scope, setScope] = useState<Scope>("active");
  const all = scope === "all";
  const invites = useQuery({ ...invitesQuery(org, !all), enabled: rights.has("members.view") });
  const { none, unsure } = useNothingAtAll(invites, !all, invitesQuery(org, false));
  const members = useQuery({ ...orgMembersQuery(org), enabled: rights.has("members.view") });
  const projects = useQuery(orgProjectsQuery(org, true));
  const [revoking, setRevoking] = useState<InviteView | null>(null);
  const [revokeOpen, setRevokeOpen] = useState(false);
  const [again, setAgain] = useState<InviteDraft | null>(null);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [bulkOpen, setBulkOpen] = useState(false);
  const [now] = useState(Date.now);
  const phone = useBar();
  const canInvite = rights.has("members.invite");
  const canRevoke = rights.has("members.invites.revoke");

  const resend = useApiMutation({
    mutationFn: async (i: InviteView) => data(await api.POST("/platform/v1/orgs/{org}/invites/{invite}/resend", { params: { path: { org, invite: i.id } } })),
    invalidates: [["orgs", org, "invites"]],
    onSuccess: (i) => toast(t("org.invites.resent", "Invitation sent to {email} again", { email: i.email })),
  });
  const revoke = (i: InviteView) => {
    setRevoking(i);
    setRevokeOpen(true);
  };

  const invitedBy = (user: string | null | undefined) => {
    if (!user) return t("org.invites.byInstanceAdmin", "Invited by an instance admin");
    const name = members.data?.find((m) => m.user.id === user)?.user.name;
    return name ? t("org.invites.by", "Invited by {name}", { name }) : t("org.invites.byFormerMember", "Invited by a former member");
  };
  // A revoked invitation sent again, without the projects archived or deleted since.
  const draftOf = (i: InviteView): InviteDraft => ({
    email: i.email,
    role: i.role?.id ?? "member",
    projectRoles: i.project_roles
      .filter((r) => projects.data?.some((p) => p.id === r.project_id && !p.archived_at))
      .map((r) => ({ project_id: r.project_id, role: r.role.id })),
  });
  const projectName = (id: string) => projects.data?.find((p) => p.id === id)?.name ?? t("org.invites.aProject", "A project");
  const list = [...(invites.data ?? [])].sort((a, b) => b.created_at.localeCompare(a.created_at));
  const items = list.map((i) => {
    const pending = i.status === "pending";
    const expiry = pending ? expiresIn(i.expires_at, now) : null;
    const shown = i.project_roles.slice(0, 1);
    const more = i.project_roles.length - shown.length;
    return {
      id: i.id,
      textValue: i.email,
      title: i.email,
      leading: phone ? undefined : <Avatar name={i.email} size={32} decorative />,
      subtitle: (
        <>
          {invitedBy(i.invited_by)}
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
      meta: (
        <>
          {!pending && (
            <Status tone={STATE_TONE[i.status]} size="sm">
              {inviteStateLabel(i.status)}
            </Status>
          )}
          {i.role && <Badge>{i.role.name}</Badge>}
          {shown.map((r) => (
            <Badge key={r.project_id} shrink>{`${projectName(r.project_id)} · ${r.role.name}`}</Badge>
          ))}
          {more > 0 && <Badge>{t("org.invites.moreProjects", "{count, plural, one {+# project} other {+# projects}}", { count: more })}</Badge>}
        </>
      ),
      date: invitedOn(i, mails),
      actions:
        (pending || i.status === "expired") && (canInvite || canRevoke) ? (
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
              {canInvite && mails && (
                <Menu.Item icon={icons.mail} onClick={() => resend.mutate(i)}>
                  {t("org.invites.resend", "Resend")}
                </Menu.Item>
              )}
              {canInvite && !mails && (
                <Menu.Item icon={icons.copy} onClick={() => copyInviteLinkCommand(i.email)}>
                  {t("org.invites.copyLinkCommand", "Copy command for the link")}
                </Menu.Item>
              )}
              {canRevoke && (
                <Menu.Item icon={icons.delete} variant="danger" onClick={() => revoke(i)}>
                  {t("org.invites.revoke", "Revoke")}
                </Menu.Item>
              )}
            </Menu.Content>
          </Menu>
        ) : i.status === "revoked" && canInvite ? (
          <Button size="xs" variant="ghost" leadingIcon={icons.mail} onClick={() => setAgain(draftOf(i))}>
            {t("org.invites.inviteAgain", "Invite again")}
          </Button>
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
            selectable={!all && canRevoke}
            selectOnLeading
            selected={selected}
            onSelectedChange={setSelected}
            selectionActions={
              <SelectionAction icon={icons.delete} danger onClick={() => setBulkOpen(true)}>
                {t("org.invites.revoke", "Revoke")}
              </SelectionAction>
            }
            wrapSubtitle
            loading={invites.isPending}
            ghost={invites.isPending && { leading: !phone, meta: 1 }}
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
          <RevokeDialog org={org} invite={revoking} open={revokeOpen} onOpenChange={setRevokeOpen} />
        </DialogScope>
      )}
      <DialogScope open={bulkOpen}>
        <RevokeManyDialog
          org={org}
          invites={list.filter((i) => selected.has(i.id))}
          open={bulkOpen}
          onOpenChange={setBulkOpen}
          onDone={() => setSelected(new Set())}
        />
      </DialogScope>
      {again && <InviteDialog org={org} from={again} onClose={() => setAgain(null)} />}
    </>
  );
}

// Revokes each selected invitation in turn, and says which couldn't be.
function RevokeManyDialog({
  org,
  invites,
  open,
  onOpenChange,
  onDone,
}: {
  org: string;
  invites: InviteView[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onDone: () => void;
}) {
  const revoke = useApiMutation({
    mutationFn: async (list: InviteView[]) => {
      const failed: string[] = [];
      for (const i of list) {
        try {
          await api.DELETE("/platform/v1/orgs/{org}/invites/{invite}", { params: { path: { org, invite: i.id } } });
        } catch {
          failed.push(i.email);
        }
      }
      return { revoked: list.length - failed.length, failed };
    },
    invalidates: [["orgs", org, "invites"]],
    onSuccess: ({ revoked, failed }) => {
      onOpenChange(false);
      onDone();
      if (revoked) toast(t("org.invites.revokedMany", "{count, plural, one {# invitation revoked} other {# invitations revoked}}", { count: revoked }));
      if (failed.length)
        toast.error(
          t("org.invites.revokeFailed", "{count, plural, one {# invitation couldn't be revoked} other {# invitations couldn't be revoked}}: {emails}.", {
            count: failed.length,
            emails: failed.join(", "),
          }),
        );
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("org.invites.revokeManyConfirm", "{count, plural, one {Revoke # invitation?} other {Revoke # invitations?}}", { count: invites.length })}
      description={t("org.invites.revokeManyHint", "Their links stop working; you can invite the addresses again later.")}
      confirmLabel={t("org.invites.revokeMany", "{count, plural, one {Revoke # invitation} other {Revoke # invitations}}", { count: invites.length })}
      loading={revoke.isPending}
      onConfirm={() => revoke.mutateAsync(invites)}
    />
  );
}

function RevokeDialog({ org, invite, open, onOpenChange }: { org: string; invite: InviteView; open: boolean; onOpenChange: (open: boolean) => void }) {
  const revoke = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/invites/{invite}", { params: { path: { org, invite: invite.id } } });
    },
    invalidates: [["orgs", org, "invites"]],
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
