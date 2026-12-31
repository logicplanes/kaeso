import { useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { AlertDialog, Button, DialogScope, SettingsGroup, SettingsRow, Section, Text, icons } from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { api, data } from "~/api/client";
import type { MyMembership } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { everyProjectRights, membershipsQuery, useMemberships, useSession } from "~/auth/session";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { projectPath } from "~/shell/pages";
import { ProjectPicture } from "~/kaeso/project-picture";
import { PageEmpty, SettingsPage } from "~/shell/settings-page";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

export function MembershipsPage() {
  const memberships = useMemberships();
  const [leaving, setLeaving] = useState<MyMembership | null>(null);
  const [leaveOpen, setLeaveOpen] = useState(false);
  const leave = (m: MyMembership) => {
    setLeaving(m);
    setLeaveOpen(true);
  };
  return (
    <SettingsPage title={t("account.memberships", "Memberships")} context={t("account.title", "Account")}>
      {memberships.length === 0 && (
        <PageEmpty
          icon={icons.organization}
          title={t("account.noMemberships", "You don't belong to an organization")}
          description={t("account.noMembershipsHint", "The organizations you join, and your projects in them, appear here.")}
        />
      )}
      {memberships.map((m) => (
        <Section spacing="settings" key={m.org_id} title={m.org_name}>
          <SettingsGroup aria-label={t("account.projectsIn", "Projects in {org}", { org: m.org_name })}>
            {m.org_state === "scheduled_for_deletion" && (
              <SettingsRow
                danger
                title={t("account.scheduledForDeletion", "Scheduled for deletion")}
                description={
                  m.org_deletion_due_at
                    ? t("account.readOnlyUntil", "Read-only until {date}; an owner can restore it.", { date: formatDate(m.org_deletion_due_at) })
                    : t("account.readOnlyUntilDeleted", "Read-only until it's deleted; an owner can restore it.")
                }
              />
            )}
            <SettingsRow title={t("account.yourRole", "Your role")} value={m.role.name} />
            {m.projects.length === 0 ? (
              <SettingsRow
                title={
                  <Text tone="secondary" weight="regular">
                    {t("account.noProjectsHint", "You belong to none of its projects.")}
                  </Text>
                }
              />
            ) : (
              m.projects.map((p) => (
                <SettingsRow
                  key={p.id}
                  title={
                    <span className="flex items-center gap-8">
                      <ProjectPicture org={m.org_id} project={p} />
                      {p.name}
                    </span>
                  }
                  value={p.role.name}
                  href={projectPath(m.org_id, p.id)}
                />
              ))
            )}
          </SettingsGroup>
          <SettingsGroup className="mt-12" aria-label={t("account.emailsAbout", "Emails about {org}", { org: m.org_name })}>
            <OrgEmails membership={m} />
            {m.org_state !== "scheduled_for_deletion" && <LeaveRow membership={m} onLeave={() => leave(m)} />}
          </SettingsGroup>
        </Section>
      ))}
      {leaving && (
        <DialogScope open={leaveOpen}>
          <LeaveDialog membership={leaving} open={leaveOpen} onOpenChange={setLeaveOpen} />
        </DialogScope>
      )}
    </SettingsPage>
  );
}

function LeaveDialog({ membership, open, onOpenChange }: { membership: MyMembership; open: boolean; onOpenChange: (open: boolean) => void }) {
  const queryClient = useQueryClient();
  // The membership lists the projects joined by name; a role or a group can reach every other one too.
  const everyProject = everyProjectRights(useSession(), membership.org_id).size > 0;
  const leave = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/me/memberships/{org}", { params: { path: { org: membership.org_id } } });
    },
    onSuccess: () => {
      onOpenChange(false);
      toast(t("account.leftOrg", "You left {org}", { org: membership.org_name }));
      void queryClient.invalidateQueries({ queryKey: ["session"] });
      void queryClient.invalidateQueries({ queryKey: ["me"] });
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={t("account.leaveConfirm", "Leave organization?")}
      description={tRich(
        "account.leaveConfirmHint",
        "You leave {org} and {count, plural, =0 {its projects} one {# project} other {# projects}}; your keys there are archived, and their limits go.",
        { org: <Named>{membership.org_name}</Named>, count: everyProject ? 0 : membership.projects.length },
      )}
      confirmLabel={t("account.leaveOrg", "Leave organization")}
      loading={leave.isPending}
      onConfirm={() => leave.mutateAsync()}
    />
  );
}

function LeaveRow({ membership: m, onLeave }: { membership: MyMembership; onLeave: () => void }) {
  return (
    <SettingsRow
      title={t("account.leaveOrg", "Leave organization")}
      description={
        m.last_owner
          ? t("account.soleOwner", "You're its only owner; make someone else an owner first.")
          : t("account.leaveHint", "You lose its projects, and your keys there are archived.")
      }
      control={
        <Button size="sm" aria-label={t("account.leaveOrg", "Leave organization")} disabled={m.last_owner} onClick={onLeave}>
          {t("account.leave", "Leave")}
        </Button>
      }
    />
  );
}

function OrgEmails({ membership: m }: { membership: MyMembership }) {
  const queryClient = useQueryClient();
  const mute = useApiMutation({
    mutationFn: async (muted: boolean) =>
      data(await api.PUT("/platform/v1/me/memberships/{org}/notifications", { params: { path: { org: m.org_id } }, body: { muted } })),
    onSuccess: ({ muted }) => {
      queryClient.setQueryData(membershipsQuery.queryKey, (all: MyMembership[] | undefined) =>
        all?.map((x) => (x.org_id === m.org_id ? { ...x, notifications_muted: muted } : x)),
      );
      toast.success(
        muted
          ? t("account.orgEmailsOff", "Emails about {org} stopped", { org: m.org_name })
          : t("account.orgEmailsOn", "Emails about {org} back on", { org: m.org_name }),
      );
    },
  });
  const muted = mute.isPending ? mute.variables : m.notifications_muted;
  return (
    <SettingsRow
      title={t("account.emailMeAboutOrg", "Email me about this organization")}
      description={t("account.emailMeAboutOrgHint", "Security emails arrive either way.")}
      control={
        <SavedSwitch aria-label={t("account.emailMeAboutOrg", "Email me about this organization")} checked={!muted} save={(on) => mute.mutateAsync(!on)} />
      }
    />
  );
}
