import { useColorsOf } from "~/kaeso/project-picture";
import { SummaryFacts, type SummaryFact } from "~/kaeso/summary-facts";
import { useState } from "react";
import { keepPreviousData, useInfiniteQuery, useQuery } from "@tanstack/react-query";
import {
  Avatar,
  Badge,
  Button,
  Combobox,
  Dialog,
  DialogScope,
  Empty,
  Input,
  KeyValue,
  List,
  SettingsGroup,
  SettingsRow,
  Section,
  Skeleton,
  StepDialog,
  icons,
} from "@logicplanes/kaeso-ui";
import { formatBytes, formatDate, formatNumber, formatTokens, formatUSD } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { InstanceOrgUsage, InstanceOrgView } from "~/api/generated/types";
import { instanceOrgMembersQuery, instanceOrgProjectsQuery, instanceOrgQuery, instanceOrgUsageQuery, instanceUsersQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { useSendsEmail } from "~/auth/sends-email";
import { useSession } from "~/auth/session";
import { userStateLabel } from "~/format/labels";
import { grantLabel } from "~/kaeso/grant";
import { CopyValue } from "~/kaeso/setting-controls";
import { toast } from "~/shell/toast";
import { InstancePage } from "./instance-page";
import { DeleteNowDialog, useRestoreOrg } from "./org-deletion";
import { TypeToConfirm } from "~/kaeso/type-to-confirm";
import { t } from "~/i18n";
import { orgSignIn } from "./sign-in";
import { PageSection } from "~/shell/settings-page";
import { useEdited } from "~/kaeso/unsaved";

const TOUCHED = [["instance", "orgs"], ["session"], ["me", "memberships"]];

export function InstanceOrgPage({ org }: { org: string }) {
  const view = useQuery(instanceOrgQuery(org));
  const session = useSession();
  const member = session.memberships.some((m) => m.org_id === org);
  const o = view.data;
  if (view.isError) {
    const gone = isApiError(view.error) && view.error.type === "not_found";
    return (
      <InstancePage title={t("common.organization", "Organization")}>
        <Empty
          icon={icons.organization}
          title={
            gone
              ? t("instance.orgGone", "This organization doesn't exist or was removed.")
              : t("instance.orgUnavailable", "This organization can't be shown right now.")
          }
          actions={
            <Button size="sm" href="/settings/instance/orgs">
              {t("instance.backToOrgs", "Back to organizations")}
            </Button>
          }
        />
      </InstancePage>
    );
  }
  return (
    <InstancePage
      title={o?.name ?? t("common.organization", "Organization")}
      {...(member && o?.state === "active"
        ? {
            actions: (
              <Button size="sm" href={`/orgs/${org}`}>
                {t("instance.openOrg", "Open organization")}
              </Button>
            ),
          }
        : {})}
    >
      {o?.state === "scheduled_for_deletion" && (
        <Section spacing="settings">
          <SettingsGroup>
            <ScheduledRows o={o} />
          </SettingsGroup>
        </Section>
      )}
      <Usage org={org} />
      {!o ? (
        <PageSection title={t("common.organization", "Organization")} description={factsHint()}>
          <Skeleton announce lines={4} />
        </PageSection>
      ) : (
        <>
          <Facts org={org} o={o} />
          <Members org={org} count={o.members} />
          <Projects org={org} count={o.projects} />
          {o.state !== "scheduled_for_deletion" && session.org_deletion.allowed && (
            <Section spacing="settings">
              <SettingsGroup>
                <ScheduleDeletionRow o={o} />
              </SettingsGroup>
            </Section>
          )}
        </>
      )}
    </InstancePage>
  );
}

function Usage({ org }: { org: string }) {
  const usage = useQuery(instanceOrgUsageQuery(org));
  const u = usage.data;
  return (
    <Section spacing="settings" title={t("instance.last30Days", "Last 30 days")}>
      <SummaryFacts aria-label={t("instance.usage30Days", "Usage in the last 30 days")} loading={!u} items={u ? usageFacts(u) : loadingFacts()} />
    </Section>
  );
}

function usageFacts(u: InstanceOrgUsage): SummaryFact[] {
  const n = u.requests_30d;
  const perRequest = (v: number) => v / n;
  return [
    {
      label: t("common.requests", "Requests"),
      value: formatNumber(n),
      detail: n ? t("instance.perDay", "{count} per day", { count: formatNumber(Math.round(n / 30)) }) : t("instance.noneInPeriod", "None in this period"),
    },
    {
      label: t("common.tokens", "Tokens"),
      value: formatTokens(u.tokens_30d),
      detail: n ? t("instance.perRequest", "{value} per request", { value: formatTokens(Math.round(perRequest(u.tokens_30d))) }) : undefined,
    },
    {
      label: t("common.cost", "Cost"),
      value: formatUSD(u.cost_30d),
      detail: n
        ? t("instance.perRequest", "{value} per request", { value: formatUSD(perRequest(Number(u.cost_30d)).toFixed(8), { significant: 2 }) })
        : undefined,
    },
    {
      label: t("instance.logs", "Logs"),
      value: u.log_logical_bytes == null ? t("instance.logsOffValue", "Off") : formatBytes(u.log_logical_bytes),
      detail: u.log_entries == null ? undefined : t("instance.entryCount", "{count, plural, one {# entry} other {# entries}}", { count: u.log_entries }),
    },
  ];
}

const loadingFacts = (): SummaryFact[] =>
  [t("common.requests", "Requests"), t("common.tokens", "Tokens"), t("common.cost", "Cost"), t("instance.logs", "Logs")].map((label) => ({ label, value: "" }));

const factsHint = () => t("instance.orgPageHint", "You see its metadata, not its content; changes go in its audit log.");

function Facts({ org, o }: { org: string; o: InstanceOrgView }) {
  return (
    <PageSection title={t("common.organization", "Organization")} description={factsHint()}>
      <SettingsGroup>
        <SettingsRow title={t("common.name", "Name")} description={o.name} control={<Rename o={o} />} />
        <SettingsRow
          title={t("instance.orgId", "Organization id")}
          control={<CopyValue value={o.id} label={t("instance.copyOrgId", "Copy organization id")} />}
        />
        <SettingsRow title={t("common.created", "Created")} value={formatDate(o.created_at)} />
        <SettingsRow
          title={t("instance.signIn", "Sign-in")}
          description={t("instance.signInHint", "What the organization requires of its members.")}
          value={orgSignIn(o)}
        />
        <SettingsRow
          title={t("instance.requestLogs", "Request logs")}
          description={
            o.content_logging
              ? t("instance.keptWithContent", "Metadata kept {metadata} days, content {content} days.", {
                  metadata: o.metadata_retention_days,
                  content: o.content_retention_days,
                })
              : t("instance.keptMetadata", "Metadata kept {metadata} days.", { metadata: o.metadata_retention_days })
          }
          value={o.content_logging ? t("instance.withContent", "With content") : t("instance.metadataOnly", "Metadata only")}
        />
        <SettingsRow
          title={t("instance.owners", "Owners")}
          description={
            o.owners === 0
              ? t("instance.noOwners", "Nobody can manage it until an owner is appointed.")
              : t("instance.ownerCount", "{count, plural, one {# owner} other {# owners}}", { count: o.owners })
          }
          control={o.state === "active" ? <AppointOwner org={org} hasOwner={o.owners > 0} /> : undefined}
        />
      </SettingsGroup>
    </PageSection>
  );
}

function Members({ org, count }: { org: string; count: number }) {
  const members = useQuery(instanceOrgMembersQuery(org));
  const list = members.data ?? [];
  const description =
    count > list.length && list.length
      ? t("instance.firstMembers", "The first {shown} of {count, plural, one {# member} other {# members}}.", {
          shown: formatNumber(list.length),
          count,
        })
      : undefined;
  return (
    <Section spacing="settings" title={t("common.members", "Members")} {...(description ? { description } : {})}>
      {!members.isPending && list.length === 0 ? (
        <Empty size="compact" title={t("instance.noMembers", "No members.")} />
      ) : (
        <List
          aria-label={t("common.members", "Members")}
          density="comfortable"
          loading={members.isPending}
          items={list.map((m) => ({
            id: m.user.id,
            textValue: m.user.name,
            title: m.user.name,
            subtitle: m.user.email ?? undefined,
            leading: <Avatar name={m.user.name} {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} size={32} decorative />,
            meta: (
              <>
                {m.user.state !== "active" && <Badge tone="warning">{userStateLabel(m.user.state)}</Badge>}
                <Badge>{grantLabel(m.grant)}</Badge>
              </>
            ),
            date: formatDate(m.joined_at),
          }))}
        />
      )}
    </Section>
  );
}

function Projects({ org, count }: { org: string; count: number }) {
  const projects = useQuery(instanceOrgProjectsQuery(org));
  const list = projects.data ?? [];
  const colors = useColorsOf(projects.data);
  const description =
    count > list.length && list.length
      ? t("instance.firstProjects", "The first {shown} of {count, plural, one {# project} other {# projects}}.", {
          shown: formatNumber(list.length),
          count,
        })
      : undefined;
  return (
    <Section spacing="settings" title={t("common.projects", "Projects")} {...(description ? { description } : {})}>
      {!projects.isPending && list.length === 0 ? (
        <Empty size="compact" title={t("instance.noProjects", "No projects.")} />
      ) : (
        <List
          aria-label={t("common.projects", "Projects")}
          loading={projects.isPending}
          items={list.map((p) => ({
            id: p.id,
            textValue: p.name,
            title: p.name,
            leading: <Avatar name={p.name} src={p.avatar_url ?? undefined} color={colors.get(p.id)} kind="org" size={20} decorative />,
            meta: p.archived_at ? <Badge>{t("common.archived", "Archived")}</Badge> : undefined,
            date: formatDate(p.created_at),
          }))}
        />
      )}
    </Section>
  );
}

function AppointOwner({ org, hasOwner }: { org: string; hasOwner: boolean }) {
  const [open, setOpen] = useState(false);
  const members = useQuery(instanceOrgMembersQuery(org));
  const owners = new Set((members.data ?? []).filter((m) => m.grant.role.id === "owner").map((m) => m.user.id));
  return (
    <>
      <Button size="sm" variant={hasOwner ? "secondary" : "primary"} onClick={() => setOpen(true)}>
        {t("instance.addOwner", "Add owner")}
      </Button>
      <DialogScope open={open}>
        <AppointOwnerDialog org={org} owners={owners} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </>
  );
}

function AppointOwnerDialog({
  org,
  owners,
  open,
  onOpenChange: setOpen,
}: {
  org: string;
  owners: Set<string>;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const session = useSession();
  const [user, setUser] = useState<string | null>(null);
  const unsaved = useEdited([user]);
  const [query, setQuery] = useState("");
  const users = useInfiniteQuery({ ...instanceUsersQuery(query, "active"), enabled: open, placeholderData: keepPreviousData });
  const me = session.user.id;
  const appoint = useApiMutation({
    mutationFn: async (id: string) => data(await api.POST("/platform/v1/instance/orgs/{org}/owner", { params: { path: { org } }, body: { user_id: id } })),
    invalidates: TOUCHED,
    onSuccess: (_o, id) => {
      setOpen(false);
      toast.success(id === me ? t("instance.youreOwner", "You're an owner now") : t("instance.ownerAdded", "Owner added"));
    },
  });
  const add = (id: string | null) => {
    if (id && !appoint.isPending) appoint.mutate(id);
  };
  const appointing = (id: string | null) => appoint.isPending && appoint.variables === id;
  return (
    <Dialog
      busy={appoint.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={setOpen}
      size="sm"
      title={t("instance.addOwnerTitle", "Add owner")}
      description={t("instance.addOwnerHint", "They manage it with every right; it's recorded in its audit log.")}
      onSubmit={() => add(user)}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!user || (appoint.isPending && !appointing(user))}
            {...(user ? {} : { disabledReason: t("instance.chooseUser", "Choose a user") })}
            loading={appointing(user)}
            onClick={() => add(user)}
          >
            {t("instance.addOwnerSubmit", "Add owner")}
          </Button>
        </>
      }
    >
      <Combobox
        label={t("instance.user", "User")}
        placeholder={t("instance.searchUsers", "Search users")}
        options={(users.data?.pages.flatMap((p) => p.data) ?? [])
          .filter((u) => !owners.has(u.id))
          .map((u) => ({
            value: u.id,
            label: u.name,
            description: u.email ?? undefined,
            leading: <Avatar name={u.name} {...(u.avatar_url ? { src: u.avatar_url } : {})} size={20} decorative />,
          }))}
        loading={users.isFetching}
        onInputValueChange={setQuery}
        searchDelay={250}
        value={user}
        onValueChange={(v: string | null) => setUser(v)}
        disabled={appoint.isPending}
        emptyText={t("instance.noUsersMatch", "No users match")}
      />
      {!owners.has(me) && (
        <Button size="sm" className="mt-12 self-start" disabled={appoint.isPending && !appointing(me)} loading={appointing(me)} onClick={() => add(me)}>
          {t("instance.addMe", "Add me")}
        </Button>
      )}
    </Dialog>
  );
}

function ScheduledRows({ o }: { o: InstanceOrgView }) {
  const session = useSession();
  const restore = useRestoreOrg();
  const [deleting, setDeleting] = useState(false);
  return (
    <>
      <SettingsRow
        danger
        title={
          o.deletion_due_at
            ? t("instance.deletionOn", "Deletion on {date}", { date: formatDate(o.deletion_due_at) })
            : t("instance.scheduledForDeletion", "Scheduled for deletion")
        }
        description={t("instance.scheduledHint", "Read-only until then; restoring makes its keys work again.")}
        control={
          <Button size="sm" variant="primary" loading={restore.isPending} onClick={() => restore.mutate(o.id)}>
            {t("instance.restoreOrg", "Restore organization")}
          </Button>
        }
      />
      {session.org_deletion.allowed && (
        <SettingsRow
          title={t("instance.deleteNow", "Delete now")}
          description={t("instance.deleteNowHint", "Removes it for good instead of on its date.")}
          control={
            <Button size="sm" variant="danger-secondary" aria-label={t("instance.deleteNow", "Delete now")} onClick={() => setDeleting(true)}>
              {t("common.delete", "Delete")}
            </Button>
          }
        />
      )}
      {deleting && <DeleteNowDialog org={o} onClose={() => setDeleting(false)} />}
    </>
  );
}

function Rename({ o }: { o: InstanceOrgView }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <Button size="sm" onClick={() => setOpen(true)}>
        {t("common.rename", "Rename")}
      </Button>
      <DialogScope open={open}>
        <RenameDialog o={o} open={open} onOpenChange={setOpen} />
      </DialogScope>
    </>
  );
}

function RenameDialog({ o, open, onOpenChange }: { o: InstanceOrgView; open: boolean; onOpenChange: (open: boolean) => void }) {
  const [name, setName] = useState(o.name);
  const unsaved = useEdited([name]);
  const trimmed = name.trim();
  const rename = useApiMutation({
    mutationFn: async () => data(await api.PATCH("/platform/v1/instance/orgs/{org}", { params: { path: { org: o.id } }, body: { name: trimmed } })),
    invalidates: TOUCHED,
    onSuccess: (r) => {
      onOpenChange(false);
      toast.success(t("instance.orgRenamed", "Renamed to {name}", { name: r.name }));
    },
  });
  const unchanged = trimmed === o.name;
  const reason = !trimmed
    ? t("instance.enterName", "Enter a name")
    : trimmed.length > 100
      ? t("instance.nameTooLong", "Use at most 100 characters")
      : unchanged
        ? t("instance.enterNewName", "Enter a new name")
        : undefined;
  return (
    <Dialog
      busy={rename.isPending}
      open={open}
      unsaved={unsaved}
      onOpenChange={onOpenChange}
      size="sm"
      title={t("instance.renameOrg", "Rename organization")}
      description={t("instance.renameOrgHint", "Its members see the new name at once.")}
      onSubmit={() => !reason && rename.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            loading={rename.isPending}
            onClick={() => rename.mutate()}
          >
            {t("common.rename", "Rename")}
          </Button>
        </>
      }
    >
      <Input label={t("common.name", "Name")} value={name} onChange={(e) => setName(e.target.value)} autoComplete="off" autoFocus />
    </Dialog>
  );
}

function ScheduleDeletionRow({ o }: { o: InstanceOrgView }) {
  const session = useSession();
  const [open, setOpen] = useState(false);
  const description = t("instance.deleteOrgHint", "Read-only for {count, plural, one {# day} other {# days}}, then deleted for good.", {
    count: session.org_deletion.grace_days,
  });
  return (
    <>
      <SettingsRow
        title={t("instance.deleteOrg", "Delete organization")}
        description={description}
        control={
          <Button size="sm" variant="danger-secondary" aria-label={t("instance.deleteOrg", "Delete organization")} onClick={() => setOpen(true)}>
            {t("common.delete", "Delete")}
          </Button>
        }
      />
      {open && <ScheduleDeletionDialog o={o} days={session.org_deletion.grace_days} onClose={() => setOpen(false)} />}
    </>
  );
}

function ScheduleDeletionDialog({ o, days, onClose }: { o: InstanceOrgView; days: number; onClose: () => void }) {
  const [typed, setTyped] = useState("");
  const schedule = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/orgs/{org}/schedule-deletion", { params: { path: { org: o.id } } })),
    invalidates: TOUCHED,
    onSuccess: (r) => {
      toast(
        r.deletion_due_at
          ? t("instance.orgWillBeDeleted", "{name} will be deleted on {date}", { name: r.name, date: formatDate(r.deletion_due_at) })
          : t("instance.orgScheduled", "{name} is scheduled for deletion", { name: r.name }),
      );
      onClose();
    },
  });
  const mails = useSendsEmail();
  const matches = typed.trim() === o.name;
  return (
    <StepDialog
      open
      onOpenChange={(open) => !open && onClose()}
      title={t("instance.deleteNamed", "Delete organization?")}
      tone="danger"
      submitLabel={t("instance.deleteOrg", "Delete organization")}
      submitting={schedule.isPending}
      onSubmit={() => matches && schedule.mutate()}
      steps={[
        {
          id: "confirm",
          description: t(
            "instance.whatHappensHint",
            "Its keys stop at once; it stays read-only for {count, plural, one {# day} other {# days}}, then goes for good.",
            { count: days },
          ),
          blockedReason: matches ? undefined : t("instance.typeNameBlocked", "Type {name} to confirm", { name: o.name }),
          content: (
            <div className="flex flex-col gap-16">
              <KeyValue
                items={[
                  { label: t("common.organization", "Organization"), value: o.name },
                  { label: t("common.members", "Members"), value: formatNumber(o.members) },
                  { label: t("common.projects", "Projects"), value: formatNumber(o.projects) },
                  {
                    label: t("instance.toldByEmail", "Told by email"),
                    value: mails
                      ? t("instance.toldByEmailWho", "Its members and the instance admins")
                      : t("instance.toldByEmailNobody", "Nobody; this install sends no email"),
                  },
                ]}
              />
              <TypeToConfirm word={o.name} value={typed} onChange={setTyped} />
            </div>
          ),
        },
      ]}
    />
  );
}
