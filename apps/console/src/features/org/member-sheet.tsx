import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, Badge, Button, DialogScope, Empty, KeyValue, List, Section, Sheet, Skeleton, Text, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { MemberView } from "~/api/generated/types";
import { memberGroupsQuery } from "~/api/queries/groups";
import { orgMembersQuery } from "~/api/queries/orgs";
import { memberRightsQuery } from "~/api/queries/rights";
import { useApiMutation } from "~/auth/mutation";
import { useOrgGiver } from "~/auth/givers";
import { useNeedsRight } from "~/auth/needs-right";
import { everyProjectRights, useMembership, useOrgRights, useSession } from "~/auth/session";
import { useViewAs, viewAsMember } from "~/auth/view-as";
import { userStateLabel } from "~/format/labels";
import { t } from "~/i18n";
import { leaveUnsaved, useUnsaved } from "~/kaeso/unsaved";
import { Share, lastDays } from "~/kaeso/share";
import { common } from "~/i18n/common";
import { AccessView } from "~/kaeso/access-view";
import { AuditLinks } from "~/kaeso/audit-links";
import { useCatalogue } from "~/kaeso/catalogue";
import { asGrant, sameGrant, type Grant } from "~/kaeso/grant";
import { GrantEditor } from "~/kaeso/rights-editor";
import { ProjectPicture } from "~/kaeso/project-picture";
import { holdsAll, rolesOfScope, useRoles } from "~/kaeso/roles";
import { projectPath } from "~/shell/pages";
import { toast } from "~/shell/toast";
import { useStartViewAs } from "~/shell/view-as-host";
import { groupSourceLabel } from "./groups-panel";

const memberQuery = (org: string, user: string) => ({
  queryKey: ["orgs", org, "members", "one", user],
  queryFn: async (): Promise<MemberView> => data(await api.GET("/platform/v1/orgs/{org}/members/{user}", { params: { path: { org, user } } })),
});

export function OrgMemberSheet({ org, userId, onClose }: { org: string; userId: string | undefined; onClose: () => void }) {
  const member = useQuery({ ...memberQuery(org, userId ?? ""), enabled: !!userId });
  return (
    <Sheet open={!!userId} onOpenChange={(o) => !o && onClose()} modal={false} size="md" title={member.data?.user.name ?? t("org.member.title", "Member")}>
      {userId && <MemberBody key={userId} org={org} userId={userId} onClose={onClose} />}
    </Sheet>
  );
}

const memberInvalidations = (org: string) => [["orgs", org, "members"], ["orgs", org, "roles"], ["session"]];

function MemberBody({ org, userId, onClose }: { org: string; userId: string; onClose: () => void }) {
  const navigate = useNavigate();
  const needs = useNeedsRight(org);
  const session = useSession();
  const rights = useOrgRights(org);
  const membership = useMembership(org);
  const giver = useOrgGiver(org);
  const cat = useCatalogue(org);
  const roles = useRoles(org);
  const member = useQuery(memberQuery(org, userId));
  const access = useQuery({ ...memberRightsQuery(org, userId), enabled: rights.has("members.view") });
  const members = useQuery({ ...orgMembersQuery(org), enabled: rights.has("members.view") });
  const groups = useQuery({ ...memberGroupsQuery(org, userId), enabled: rights.has("members.view") });
  const [grant, setGrant] = useState<Grant | null>(null);
  const unsaved = useUnsaved(!!grant && !!member.data && !sameGrant(grant, asGrant(member.data.grant)), "member");
  const roleBox = useRef<HTMLDivElement | null>(null);
  const refocus = useRef(false);
  const reset = () => {
    refocus.current = roleBox.current?.contains(document.activeElement) ?? false;
    setGrant(null);
  };
  useEffect(() => {
    if (grant || !refocus.current) return;
    refocus.current = false;
    roleBox.current?.querySelector<HTMLElement>("button:not([disabled])")?.focus();
  });
  const startViewAs = useStartViewAs();
  const previewing = !!useViewAs();
  const [removing, setRemoving] = useState(false);
  const [transferring, setTransferring] = useState(false);

  const save = useApiMutation({
    mutationFn: async (g: Grant) => data(await api.PATCH("/platform/v1/orgs/{org}/members/{user}", { params: { path: { org, user: userId } }, body: g })),
    invalidates: memberInvalidations(org),
    onSuccess: (m) => {
      reset();
      toast.success(t("org.member.roleSaved", "{name} is {role} now", { name: m.user.name, role: m.grant.role.name }));
    },
  });

  if (member.isPending || !cat || !roles || (rights.has("members.view") && access.isPending)) return <Skeleton announce shape="fields" />;
  if (member.isError) {
    const gone = isApiError(member.error) && member.error.type === "not_found";
    return (
      <Empty
        size="md"
        icon={icons.members}
        title={gone ? t("org.member.gone", "This member doesn't exist or was removed.") : t("org.member.unavailable", "This member can't be shown right now.")}
        actions={<Button onClick={onClose}>{t("org.member.back", "Back to members")}</Button>}
      />
    );
  }
  const m = member.data;
  const self = m.user.id === session.user.id;
  const iAmOwner = membership?.role.id === "owner";
  const theyOwn = m.grant.role.id === "owner";
  const owners = (members.data ?? []).filter((x) => x.grant.role.id === "owner").length;
  const lastOwner = theyOwn && owners === 1;
  const peer = iAmOwner || (holdsAll(giver.held, m.grant.rights) && holdsAll(everyProjectRights(session, org), m.grant.project_rights ?? []));
  const why = (right: string): string | undefined =>
    !rights.has(right)
      ? needs(right)
      : theyOwn && !iAmOwner
        ? t("org.member.ownersOnly", "Only owners can change or remove an owner")
        : !peer && !self
          ? t("org.member.notPeer", "{name} holds rights you don't hold, so you can't change them", { name: m.user.name })
          : undefined;
  const lastOwnerReason = t("org.member.lastOwner", "An organization keeps at least one owner; make someone else an owner first");
  const current = asGrant(m.grant);
  const editing = grant ?? current;
  const changed = !!grant && !sameGrant(grant, current);
  const roleReason = why("members.rights.update") ?? (lastOwner ? lastOwnerReason : undefined);
  const removeReason = (self ? undefined : why("members.remove")) ?? (lastOwner ? lastOwnerReason : undefined);
  const canTransfer = iAmOwner && !theyOwn && !self && rights.has("org.ownership.transfer") && m.user.state === "active";
  const projects = access.data?.projects ?? [];

  return (
    <div className="flex flex-col gap-32">
      {unsaved.confirm}
      <KeyValue
        items={[
          { label: common.email(), value: m.user.email ?? common.none(), ...(m.user.email ? { copy: m.user.email } : {}) },
          { label: t("org.member.joined", "Joined"), value: formatDate(m.joined_at) },
          { label: t("org.member.userId", "User id"), value: m.user.id, copy: m.user.id, mono: true },
          ...(m.user.state !== "active" ? [{ label: t("org.member.account", "Account"), value: userStateLabel(m.user.state) }] : []),
        ]}
      />
      <Section title={common.role()} description={t("org.member.roleHint", "What they can do in the organization and in every project.")} spacing="none">
        <div ref={roleBox} className="flex flex-col gap-12">
          <GrantEditor cat={cat} scope="org" roles={rolesOfScope(roles, "org")} value={editing} onChange={setGrant} giver={giver} readOnly={roleReason} />
          {changed && (
            <div className="flex gap-8">
              <Button size="sm" variant="primary" loading={save.isPending} onClick={() => grant && save.mutate(grant)}>
                {t("org.saveRole", "Save role")}
              </Button>
              <Button size="sm" onClick={reset}>
                {common.cancel()}
              </Button>
            </div>
          )}
        </div>
      </Section>
      {rights.has("members.view") && (
        <Section
          title={t("org.member.access", "Access")}
          description={t("org.member.accessHint", "Every right they hold, and the role or right it comes from.")}
          spacing="none"
        >
          <div className="flex flex-col gap-24">
            <AccessView
              cat={cat}
              scope="org"
              rights={access.data?.org.rights}
              label={t("org.member.orgRights", "{name}'s rights in the organization", { name: m.user.name })}
            />
            {!!access.data?.every_project.length && (
              <div className="flex flex-col gap-8">
                <Text variant="small" weight="medium">
                  {t("org.inEveryProject", "In every project")}
                </Text>
                <AccessView
                  cat={cat}
                  scope="project"
                  rights={access.data.every_project}
                  label={t("org.member.projectRights", "{name}'s rights in every project", { name: m.user.name })}
                />
              </div>
            )}
          </div>
        </Section>
      )}
      {rights.has("members.view") && (
        <Section
          title={t("org.member.groups", "Groups")}
          description={t("org.member.groupsHint", "Groups they're in; each gives what its page says.")}
          spacing="none"
        >
          <List
            aria-label={t("org.member.groupsOf", "{name}'s groups", { name: m.user.name })}
            density="compact"
            loading={groups.isPending}
            items={(groups.data ?? []).map((g) => ({
              id: g.id,
              textValue: g.name,
              title: g.name,
              meta: <Badge>{groupSourceLabel(g.source)}</Badge>,
            }))}
            onOpen={(item) => void navigate({ to: "/settings/orgs/$org/members", params: { org }, search: { tab: "groups", group: item.id } })}
            empty={<Empty size="compact" title={t("org.member.noGroups", "In no groups")} />}
          />
        </Section>
      )}
      {rights.has("members.view") && (
        <Section title={common.projects()} description={t("org.member.projectsHint", "The projects they're in, with their role in each.")} spacing="none">
          <List
            aria-label={t("org.member.projects", "{name}'s projects", { name: m.user.name })}
            density="compact"
            loading={access.isPending}
            items={projects.map((p) => ({
              id: p.project.id,
              textValue: p.project.name,
              title: p.project.name,
              leading: <ProjectPicture org={org} project={p.project} />,
              meta: (
                <>
                  <Badge>
                    {p.role?.kind === "groups"
                      ? t("kaeso.rights.fromGroups", "From groups")
                      : (p.role?.name ?? t("org.member.throughOrgRole", "Through their organization role"))}
                  </Badge>
                </>
              ),
            }))}
            onOpen={(item) => void navigate({ href: `${projectPath(org, item.id)}/members?member=${userId}` })}
            empty={
              <Empty
                size="compact"
                title={t("org.member.noProjects", "In no projects")}
                description={t("org.member.noProjectsHint", "Add them from a project's Members page.")}
              />
            }
          />
        </Section>
      )}
      {(self || rights.has("usage.org.view")) && (
        <Section
          title={t("org.member.usage", "Usage")}
          description={
            self
              ? t("org.member.shareOwnHint", "Share your last 30 days of usage as a read-only link.")
              : t("org.member.shareHint", "Share their last 30 days of usage as a read-only link.")
          }
          spacing="none"
        >
          <div className="flex">
            <Share org={org} target={{ kind: "member", member: m.user.id, scope: m.user.name, ...lastDays(30), costs: rights.has("costs.org.view") }} />
          </div>
        </Section>
      )}
      {!self && !previewing && access.data && m.user.state === "active" && (
        <Section
          title={t("org.member.viewAsTitle", "View as")}
          description={t("org.member.viewAsHint", "See the console with their rights; nothing can be changed.")}
          spacing="none"
        >
          <div className="flex">
            <Button
              size="sm"
              onClick={() =>
                unsaved.ask(() => {
                  setGrant(null);
                  void startViewAs(viewAsMember(org, m.user, access.data));
                })
              }
            >
              {t("org.member.viewAs", "View as {name}", { name: m.user.name })}
            </Button>
          </div>
        </Section>
      )}
      {rights.has("audit_log.view") && <AuditLinks log={`/settings/orgs/${org}/audit-log`} user={m.user.id} />}
      {canTransfer && (
        <Section
          title={t("org.ownership.title", "Ownership")}
          description={t("org.member.ownershipHint", "Make them an owner in your place; you become an admin.")}
          spacing="none"
        >
          <div className="flex">
            <Button size="sm" onClick={() => setTransferring(true)}>
              {t("org.ownership.transfer", "Transfer ownership")}
            </Button>
          </div>
        </Section>
      )}
      {(self || rights.has("members.remove")) && (
        <Section title={self ? t("org.member.leaveTitle", "Leave the organization") : t("org.member.remove", "Remove from organization")} spacing="none">
          <div className="flex">
            <Button
              variant="danger-secondary"
              size="sm"
              disabled={!!removeReason}
              {...(removeReason ? { disabledReason: removeReason } : {})}
              onClick={() => setRemoving(true)}
            >
              {self ? t("org.member.leave", "Leave organization") : t("org.member.remove", "Remove from organization")}
            </Button>
          </div>
        </Section>
      )}
      <DialogScope open={transferring}>
        <TransferDialog org={org} member={m} open={transferring} onOpenChange={setTransferring} />
      </DialogScope>
      <DialogScope open={removing}>
        <RemoveDialog org={org} member={m} self={self} onRemoved={() => leaveUnsaved(onClose)} open={removing} onOpenChange={setRemoving} />
      </DialogScope>
    </div>
  );
}

function TransferDialog({ org, member, open, onOpenChange }: { org: string; member: MemberView; open: boolean; onOpenChange: (open: boolean) => void }) {
  const transfer = useApiMutation({
    mutationFn: async () =>
      data(await api.POST("/platform/v1/orgs/{org}/ownership-transfer", { params: { path: { org } }, body: { user_id: member.user.id } })),
    invalidates: [...memberInvalidations(org), ["me", "memberships"]],
    onSuccess: (m) => {
      onOpenChange(false);
      toast.success(t("org.ownership.transferred", "{name} is an owner now; you're an admin", { name: m.user.name }));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="warning"
      title={t("org.member.makeOwner", "Make {name} an owner?", { name: member.user.name })}
      description={t("org.member.makeOwnerHint", "They become an owner with every right, and you become an admin.")}
      confirmLabel={t("org.ownership.transfer", "Transfer ownership")}
      loading={transfer.isPending}
      onConfirm={() => transfer.mutateAsync()}
    />
  );
}

function RemoveDialog({
  org,
  member,
  self,
  onRemoved,
  open,
  onOpenChange,
}: {
  org: string;
  member: MemberView;
  self: boolean;
  onRemoved: () => void;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/members/{user}", { params: { path: { org, user: member.user.id } } });
    },
    invalidates: [...memberInvalidations(org), ["orgs", org, "projects"]],
    onSuccess: () => {
      toast(
        self ? t("org.member.left", "You left the organization") : t("org.member.removed", "{name} removed from the organization", { name: member.user.name }),
      );
      onRemoved();
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={
        self
          ? t("org.member.leaveConfirm", "Leave the organization?")
          : t("org.member.removeConfirm", "Remove {name} from the organization?", { name: member.user.name })
      }
      description={t("org.member.removeHint", "They leave every project, and their user keys in the organization are archived.")}
      confirmLabel={self ? t("org.member.leave", "Leave organization") : t("org.member.removeMember", "Remove member")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
