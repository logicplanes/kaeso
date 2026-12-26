import { useMemo, useState, type ReactNode } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import {
  AlertDialog,
  Avatar,
  Badge,
  Button,
  DataTable,
  Dialog,
  DialogScope,
  Empty,
  Input,
  KeyValue,
  List,
  Section,
  SettingsGroup,
  SettingsRow,
  Sheet,
  Skeleton,
  Status,
  Tabs,
  Text,
  col,
  icons,
} from "@logicplanes/kaeso-ui";
import { formatDate, formatRelative } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { InstanceUserView } from "~/api/generated/types";
import { instanceInvitesQuery, instanceUserOrgsQuery, instanceUserQuery, instanceUsersQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { useSendsEmail } from "~/auth/sends-email";
import { useSession } from "~/auth/session";
import { userStateLabel } from "~/format/labels";
import { usePageCreateAction } from "~/shell/create-action";
import { usePhone } from "~/shell/use-phone";
import { toast } from "~/shell/toast";
import { AuditLinks } from "~/kaeso/audit-links";
import { InstanceInvitesPanel } from "./invites-panel";
import { InstancePage } from "./instance-page";
import { locale, t, type Locale } from "~/i18n";
import { patchSearch, type SearchPatch } from "~/search";
import { SavedSwitch } from "~/kaeso/saved-switch";
import { PageFilters } from "~/shell/settings-page";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";
import { NoEmail, inviteLinkCommand } from "~/kaeso/no-email";
import { useEdited } from "~/kaeso/unsaved";

const STATES = ["active", "deactivated", "deleted"] as const;
type UserState = (typeof STATES)[number];

export type UsersSearch = { q?: string; state?: UserState; user?: string; invite?: boolean; tab?: "invites" };

const STATE_DOT: Record<string, "warning" | "neutral"> = { deactivated: "warning", deleted: "neutral" };
const CREATED_WIDTH: Record<Locale, number> = { en: 136, de: 144, "zh-CN": 160 };
const SIGNED_IN_WIDTH: Record<Locale, number> = { en: 128, de: 144, "zh-CN": 128 };

export function InstanceUsersPage({ search }: { search: UsersSearch }) {
  const navigate = useNavigate();
  const [q, setQ] = useState(search.q ?? "");
  const users = useInfiniteQuery(instanceUsersQuery(search.q ?? "", search.state));
  const [inviting, setInviting] = useState(!!search.invite);
  usePageCreateAction({ label: t("instance.inviteUser", "Invite user"), run: () => setInviting(true) });
  const setSearch = (patch: SearchPatch<UsersSearch>) => {
    void navigate({ to: "/settings/instance/users", search: patchSearch(search, patch, ["invite"]), replace: true });
  };
  const rows = useMemo(() => users.data?.pages.flatMap((p) => p.data) ?? [], [users.data]);

  const lang = locale();
  const phone = usePhone();
  const columns = useMemo(
    () =>
      phone
        ? phoneColumns()
        : [
            col.custom(
              { id: "name", header: t("common.name", "Name"), size: 216, priority: 1, grow: true },
              (u: InstanceUserView) => u.name,
              (_v, u) => (
                <span className="flex min-w-0 items-center gap-8">
                  <Avatar name={u.name} {...(u.avatar_url ? { src: u.avatar_url } : {})} size={20} decorative />
                  <span className="truncate">{u.name}</span>
                  {u.is_instance_admin && <Badge>{t("instance.instanceAdmin", "Instance admin")}</Badge>}
                </span>
              ),
            ),
            col.text({ id: "email", header: t("common.email", "Email"), size: 192, priority: 2 }, (u: InstanceUserView) => u.email ?? ""),
            col.text(
              { id: "managedBy", header: t("instance.managedBy", "Managed by"), size: 144, priority: 3 },
              (u: InstanceUserView) => u.managed_by?.name ?? "",
            ),
            col.custom(
              { id: "state", header: t("instance.state", "State"), size: 104, priority: 1 },
              (u: InstanceUserView) => u.state,
              (v: string) => (STATE_DOT[v] ? <Status tone={STATE_DOT[v]}>{userStateLabel(v)}</Status> : <Text>{userStateLabel(v)}</Text>),
            ),
            col.text({ id: "twoFactor", header: t("instance.twoFactor", "Two-factor"), size: 104, priority: 4 }, (u: InstanceUserView) =>
              u.totp_enabled ? t("common.on", "On") : t("common.off", "Off"),
            ),
            col.custom(
              { id: "signedIn", header: t("instance.lastSignIn", "Last sign-in"), size: SIGNED_IN_WIDTH[lang], priority: 2 },
              (u: InstanceUserView) => u.last_signed_in_at ?? "",
              (v: string) => (v ? <time dateTime={v}>{formatRelative(v)}</time> : <Text tone="tertiary">{t("common.never", "Never")}</Text>),
            ),
            col.custom(
              { id: "created", header: t("common.created", "Created"), size: CREATED_WIDTH[lang], priority: 3 },
              (u: InstanceUserView) => u.created_at,
              (v: string) => <time dateTime={v}>{formatDate(v)}</time>,
            ),
          ].map((c) => ({ ...c, enableSorting: false })),
    [lang, phone],
  );

  const invited = useQuery({ ...instanceInvitesQuery(true), meta: { quiet: true } }).data?.length;
  return (
    <InstancePage
      title={t("instance.users", "Users")}
      actions={
        <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setInviting(true)}>
          {t("instance.inviteUser", "Invite user")}
        </Button>
      }
    >
      <Tabs
        className="mt-16"
        value={search.tab ?? "users"}
        onValueChange={(next) => void navigate({ to: "/settings/instance/users", search: next === "invites" ? { tab: "invites" } : {}, replace: true })}
      >
        <Tabs.List aria-label={t("instance.users", "Users")}>
          <Tabs.Tab value="users">{t("instance.users", "Users")}</Tabs.Tab>
          <Tabs.Tab value="invites" {...(invited ? { count: invited } : {})}>
            {t("org.invites.title", "Invitations")}
          </Tabs.Tab>
        </Tabs.List>
        <Tabs.Panel value="users">
          <PageFilters
            tabs={
              <Tabs variant="pill" value={search.state ?? "all"} onValueChange={(v) => setSearch({ state: STATES.find((s) => s === v), user: undefined })}>
                <Tabs.List aria-label={t("instance.state", "State")}>
                  <Tabs.Tab value="all">{t("common.all", "All")}</Tabs.Tab>
                  {STATES.map((id) => (
                    <Tabs.Tab key={id} value={id}>
                      {userStateLabel(id)}
                    </Tabs.Tab>
                  ))}
                </Tabs.List>
              </Tabs>
            }
          >
            <div className="min-w-0 flex-1 basis-160 sm:max-w-240">
              <Input
                type="search"
                size="sm"
                aria-label={t("instance.searchUsers", "Search users")}
                placeholder={t("instance.nameOrEmail", "Name or email")}
                value={q}
                onChange={(e) => setQ(e.target.value)}
                onClear={() => {
                  setQ("");
                  setSearch({ q: undefined });
                }}
                onKeyDown={(e) => e.key === "Enter" && setSearch({ q: q.trim() || undefined, user: undefined })}
                onBlur={() => q.trim() !== (search.q ?? "") && setSearch({ q: q.trim() || undefined })}
              />
            </div>
          </PageFilters>
          <DataTable
            aria-label={t("instance.users", "Users")}
            data={rows}
            columns={columns}
            listOnPhone
            density={phone ? "comfortable" : "default"}
            getRowId={(u) => u.id}
            loading={users.isPending}
            error={users.isError && rows.length === 0 ? t("instance.usersFailed", "Users couldn't load") : undefined}
            onRetry={() => void users.refetch()}
            empty={
              search.q ? (
                <Empty
                  title={t("instance.noUsersMatchQuery", "No users match “{query}”", { query: search.q })}
                  description={t("instance.searchAnotherNameOrEmail", "Search by another name or email address.")}
                  actions={
                    <Button
                      onClick={() => {
                        setQ("");
                        setSearch({ q: undefined });
                      }}
                    >
                      {t("instance.clearSearch", "Clear search")}
                    </Button>
                  }
                />
              ) : (
                <Empty title={search.state ? noUsersIn(search.state) : t("instance.noUsers", "No users")} />
              )
            }
            hasMore={users.hasNextPage}
            loadingMore={users.isFetchingNextPage}
            onLoadMore={() => void users.fetchNextPage()}
            onRowClick={(u) => setSearch({ user: u.id })}
            activeRowId={search.user}
          />
        </Tabs.Panel>
        <Tabs.Panel value="invites">
          <InstanceInvitesPanel />
        </Tabs.Panel>
      </Tabs>
      <UserSheet userId={search.user} onClose={() => setSearch({ user: undefined })} />
      {inviting && (
        <InviteUserDialog
          onClose={() => {
            setInviting(false);
            if (search.invite) setSearch({});
          }}
        />
      )}
    </InstancePage>
  );
}

/** A phone's row: the person over their address, and at its end what is not as usual over when they last signed in. */
function phoneColumns() {
  return [
    col.custom(
      { id: "name", header: t("common.name", "Name"), size: 216, priority: 1, grow: true },
      (u: InstanceUserView) => u.name,
      (_v, u) => (
        <span className="flex w-full min-w-0 items-center gap-12">
          <Avatar name={u.name} {...(u.avatar_url ? { src: u.avatar_url } : {})} size={32} decorative />
          <span className="flex min-w-0 flex-1 flex-col gap-2">
            <Text weight="medium" truncate>
              {u.name}
            </Text>
            <Text variant="small" tone="secondary" truncate>
              {u.email ?? ""}
            </Text>
          </span>
        </span>
      ),
    ),
    col.custom(
      { id: "state", header: t("instance.state", "State"), size: 120, priority: 1 },
      (u: InstanceUserView) => u.state,
      (_v, u) => (
        <span className="flex min-w-0 flex-col items-end gap-2">
          {u.state !== "active" ? <Text variant="small">{userStateLabel(u.state)}</Text> : u.is_instance_admin && <Badge>{t("instance.admin", "Admin")}</Badge>}
          <Text variant="small" tone="secondary" truncate>
            {u.last_signed_in_at ? formatRelative(u.last_signed_in_at) : t("common.never", "Never")}
          </Text>
        </span>
      ),
      { align: "end" as const },
    ),
  ].map((c) => ({ ...c, enableSorting: false }));
}

function noUsersIn(state: UserState): string {
  if (state === "active") return t("instance.noActiveUsers", "No active users");
  if (state === "deactivated") return t("instance.noDeactivatedUsers", "No deactivated users");
  return t("instance.noDeletedUsers", "No deleted users");
}

function InviteUserDialog({ onClose }: { onClose: () => void }) {
  const [email, setEmail] = useState("");
  const unsaved = useEdited([email]);
  const mails = useSendsEmail();
  const invite = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/users/invites", { body: { email: email.trim() } })),
    invalidates: [["instance", "users"]],
    onSuccess: (i) => {
      toast.success(
        mails
          ? t("instance.invitationSent", "Invitation sent to {email}", { email: i.email })
          : t("org.invite.created", "Invitation for {email} created", { email: i.email }),
      );
      onClose();
    },
  });
  const reason = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email.trim()) ? undefined : t("instance.enterEmail", "Enter an email address");
  return (
    <Dialog
      busy={invite.isPending}
      open
      unsaved={unsaved}
      onOpenChange={(o) => !o && onClose()}
      size="sm"
      title={t("instance.inviteUser", "Invite user")}
      description={
        mails
          ? t("instance.inviteUserHint", "They get a link to create an account, and join no organization until one invites them.")
          : t("instance.inviteUserHintNoMail", "They join no organization until one invites them.")
      }
      onSubmit={() => !reason && invite.mutate()}
      footer={
        <>
          <Dialog.Close>
            <Button>{t("common.cancel", "Cancel")}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!!reason}
            {...(reason ? { disabledReason: reason } : {})}
            loading={invite.isPending}
            onClick={() => invite.mutate()}
          >
            {mails ? t("instance.sendInvitation", "Send invitation") : t("org.invite.create", "Create invitation")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-16">
        {!mails && (
          <NoEmail commands={[inviteLinkCommand(email.trim() || "name@example.com")]}>
            {t("org.invite.noMail", "Nobody is told of an invitation. Once it exists, this prints its link where the gateway runs, for you to pass on.")}
          </NoEmail>
        )}
        <Input label={t("common.email", "Email")} type="email" autoComplete="off" value={email} onChange={(e) => setEmail(e.target.value)} autoFocus />
      </div>
    </Dialog>
  );
}

function UserSheet({ userId, onClose }: { userId: string | undefined; onClose: () => void }) {
  const user = useQuery({ ...instanceUserQuery(userId ?? ""), enabled: !!userId });
  return (
    <Sheet open={!!userId} onOpenChange={(o) => !o && onClose()} modal={false} size="md" title={user.data?.name ?? t("instance.user", "User")}>
      {userId && <UserBody key={userId} userId={userId} onClose={onClose} />}
    </Sheet>
  );
}

type Confirm = "deactivate" | "sessions" | "reset-2fa" | "delete" | null;

function UserBody({ userId, onClose }: { userId: string; onClose: () => void }) {
  const session = useSession();
  const user = useQuery(instanceUserQuery(userId));
  const [confirm, setConfirm] = useState<Confirm>(null);
  const confirming = (which: Confirm) => ({ open: confirm === which, onOpenChange: (o: boolean) => !o && setConfirm(null) });
  const invalidates = [["instance", "users"]];
  const path = { params: { path: { user: userId } } };

  const reactivate = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/users/{user}/reactivate", path)),
    invalidates,
    onSuccess: (u) => toast.success(t("instance.userReactivated", "{name} reactivated", { name: u.name })),
  });
  const admin = useApiMutation({
    mutationFn: async (on: boolean) => data(await api.PUT("/platform/v1/instance/users/{user}/instance-admin", { ...path, body: { is_instance_admin: on } })),
    answers: instanceUserQuery(userId),
    invalidates: [...invalidates, ["session"]],
    onSuccess: (u) =>
      toast.success(
        u.is_instance_admin
          ? t("instance.nowAdmin", "{name} is an instance admin", { name: u.name })
          : t("instance.noLongerAdmin", "{name} is no longer an instance admin", { name: u.name }),
      ),
  });

  if (user.isPending) return <Skeleton announce lines={5} />;
  if (user.isError) {
    const gone = isApiError(user.error) && user.error.type === "not_found";
    return (
      <Empty
        size="md"
        {...(gone ? { icon: icons.members } : { icon: icons.warning, tone: "error" as const })}
        title={gone ? t("instance.userGone", "This user doesn't exist.") : t("instance.userUnavailable", "This user can't be shown right now.")}
        actions={<Button onClick={onClose}>{t("instance.backToUsers", "Back to users")}</Button>}
      />
    );
  }
  const u = user.data;
  const self = u.id === session.user.id;
  const deleted = u.state === "deleted";
  return (
    <div className="flex flex-col gap-24">
      <KeyValue
        items={[
          { label: t("common.email", "Email"), value: u.email ?? t("common.none", "None"), ...(u.email ? { copy: u.email } : {}) },
          { label: t("instance.state", "State"), value: userStateLabel(u.state) },
          { label: t("instance.twoFactor", "Two-factor"), value: u.totp_enabled ? t("common.on", "On") : t("common.off", "Off") },
          { label: t("common.created", "Created"), value: formatDate(u.created_at) },
          { label: t("instance.lastSignIn", "Last sign-in"), value: u.last_signed_in_at ? formatRelative(u.last_signed_in_at) : t("common.never", "Never") },
          { label: t("instance.userId", "User id"), value: u.id, copy: u.id, mono: true },
        ]}
      />
      {!deleted && (
        <Section title={t("instance.access", "Access")} spacing="none">
          <SettingsGroup>
            <SettingsRow
              title={t("instance.instanceAdmin", "Instance admin")}
              description={t("instance.instanceAdminHint", "Manages the install; holds no rights inside organizations.")}
              control={
                <SavedSwitch aria-label={t("instance.instanceAdmin", "Instance admin")} checked={u.is_instance_admin} save={(on) => admin.mutateAsync(on)} />
              }
            />
            {u.state === "active" ? (
              <SettingsRow
                title={t("instance.deactivate", "Deactivate")}
                description={t("instance.deactivateHint", "Blocks sign-in and disables their keys until reactivated.")}
                control={
                  <Button
                    size="sm"
                    disabled={self}
                    {...(self ? { disabledReason: t("instance.cantDeactivateSelf", "You can't deactivate yourself") } : {})}
                    onClick={() => setConfirm("deactivate")}
                  >
                    {t("instance.deactivate", "Deactivate")}
                  </Button>
                }
              />
            ) : (
              <SettingsRow
                title={t("instance.reactivate", "Reactivate")}
                description={t("instance.reactivateHint", "They can sign in again and their keys work again.")}
                control={
                  <Button size="sm" variant="primary" loading={reactivate.isPending} onClick={() => reactivate.mutate()}>
                    {t("instance.reactivate", "Reactivate")}
                  </Button>
                }
              />
            )}
            <SettingsRow
              title={t("instance.endSessions", "End sessions")}
              description={t("instance.endSessionsHint", "Signs them out everywhere.")}
              control={
                <Button size="sm" onClick={() => setConfirm("sessions")}>
                  {t("instance.endSessions", "End sessions")}
                </Button>
              }
            />
            {u.totp_enabled && (
              <SettingsRow
                title={t("instance.reset2fa", "Reset two-factor")}
                description={t("instance.reset2faHint", "Removes their authenticator app and recovery codes.")}
                control={
                  <Button size="sm" onClick={() => setConfirm("reset-2fa")}>
                    {t("instance.reset2fa", "Reset two-factor")}
                  </Button>
                }
              />
            )}
          </SettingsGroup>
        </Section>
      )}
      <UserOrgs userId={u.id} />
      <AuditLinks log="/settings/instance/audit-log" user={u.id} />
      {!deleted && (
        <Section title={t("instance.deleteUser", "Delete user")} spacing="none">
          <SettingsGroup>
            <SettingsRow
              title={t("instance.deleteUser", "Delete user")}
              description={t("instance.deleteUserHint", "Removes their name and email; history shows “Deleted user”.")}
              control={
                <Button
                  size="sm"
                  variant="danger-secondary"
                  disabled={self}
                  {...(self ? { disabledReason: t("instance.deleteSelfInProfile", "Delete your own account in your profile") } : {})}
                  onClick={() => setConfirm("delete")}
                >
                  {t("instance.deleteUser", "Delete user")}
                </Button>
              }
            />
          </SettingsGroup>
        </Section>
      )}
      <DialogScope open={confirm === "deactivate"}>
        <UserActionDialog
          {...confirming("deactivate")}
          tone="warning"
          title={t("instance.deactivateQuestion", "Deactivate user?")}
          description={tRich("instance.deactivateConfirmHint", "{name} can't sign in, their sessions end, and their keys stop until you reactivate them.", {
            name: <Named>{u.name}</Named>,
          })}
          confirmLabel={t("instance.deactivate", "Deactivate")}
          run={async () => data(await api.POST("/platform/v1/instance/users/{user}/deactivate", path))}
          invalidates={invalidates}
          onDone={(d) => {
            setConfirm(null);
            toast(t("instance.userDeactivated", "{name} deactivated", { name: d.name }));
          }}
        />
      </DialogScope>
      <DialogScope open={confirm === "sessions"}>
        <UserActionDialog
          {...confirming("sessions")}
          tone="warning"
          title={t("instance.endSessionsQuestion", "End sessions?")}
          description={tRich("instance.endSessionsConfirmHint", "{name} is signed out everywhere and gets an email about it.", {
            name: <Named>{u.name}</Named>,
          })}
          confirmLabel={t("instance.endSessions", "End sessions")}
          run={async () => {
            await api.POST("/platform/v1/instance/users/{user}/sessions/revoke", path);
          }}
          onDone={() => {
            setConfirm(null);
            toast(t("instance.sessionsEnded", "Every session ended"));
          }}
        />
      </DialogScope>
      <DialogScope open={confirm === "reset-2fa"}>
        <UserActionDialog
          {...confirming("reset-2fa")}
          tone="warning"
          title={t("instance.reset2faQuestion", "Reset two-factor authentication?")}
          description={tRich("instance.reset2faConfirmHint", "{name}'s authenticator app and recovery codes stop working; they get an email about it.", {
            name: <Named>{u.name}</Named>,
          })}
          confirmLabel={t("instance.reset2fa", "Reset two-factor")}
          run={async () => {
            await api.POST("/platform/v1/instance/users/{user}/reset-2fa", path);
          }}
          invalidates={invalidates}
          onDone={() => {
            setConfirm(null);
            toast(t("instance.twoFactorReset", "Two-factor authentication reset"));
          }}
        />
      </DialogScope>
      <DialogScope open={confirm === "delete"}>
        <UserActionDialog
          {...confirming("delete")}
          tone="danger"
          title={t("instance.deleteUserQuestion", "Delete user?")}
          description={tRich("instance.deleteUserConfirmHint", "{name}'s name and email are removed and their keys archived. This can't be undone.", {
            name: <Named>{u.name}</Named>,
          })}
          confirmLabel={t("instance.deleteUser", "Delete user")}
          confirmText={u.email ?? u.name}
          run={async () => {
            await api.DELETE("/platform/v1/instance/users/{user}", path);
          }}
          invalidates={invalidates}
          onDone={() => {
            toast(t("instance.userDeleted", "User deleted"));
            onClose();
          }}
        />
      </DialogScope>
    </div>
  );
}

function UserActionDialog<T>({
  open,
  onOpenChange,
  run,
  invalidates,
  onDone,
  ...copy
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  tone: "danger" | "warning";
  title: string;
  description: ReactNode;
  confirmLabel: string;
  confirmText?: string;
  run: () => Promise<T>;
  invalidates?: string[][];
  onDone: (result: T) => void;
}) {
  const action = useApiMutation({ mutationFn: run, invalidates, onSuccess: onDone, onError: () => onOpenChange(false) });
  return <AlertDialog {...copy} open={open} onOpenChange={onOpenChange} loading={action.isPending} onConfirm={() => action.mutateAsync()} />;
}

function UserOrgs({ userId }: { userId: string }) {
  const navigate = useNavigate();
  const orgs = useQuery(instanceUserOrgsQuery(userId));
  return (
    <Section title={t("instance.userOrgs", "Organizations")} spacing="none">
      <List
        aria-label={t("instance.userOrgs", "Organizations")}
        density="compact"
        loading={orgs.isPending}
        items={(orgs.data ?? []).map((o) => ({
          id: o.id,
          textValue: o.name,
          title: o.name,
          leading: <Avatar name={o.name} kind="org" size={20} decorative />,
          meta: (
            <>
              {o.state === "scheduled_for_deletion" && <Badge tone="warning">{t("instance.scheduledForDeletion", "Scheduled for deletion")}</Badge>}
              <Badge>{o.role.name}</Badge>
            </>
          ),
        }))}
        onOpen={(item) => void navigate({ to: "/settings/instance/orgs/$instanceOrg", params: { instanceOrg: item.id } })}
        empty={
          orgs.isError ? (
            <Empty size="compact" tone="error" title={t("instance.userOrgsFailed", "Their organizations couldn't load")} />
          ) : (
            <Empty size="compact" title={t("instance.noUserOrgs", "In no organization")} />
          )
        }
      />
    </Section>
  );
}
