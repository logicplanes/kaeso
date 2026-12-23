import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AlertDialog, Button, DialogScope, Empty, KeyValue, Section, Sheet, Skeleton, Text, icons } from "@logicplanes/kaeso-ui";
import { LoadFailed } from "~/features/org/load-failed";
import { toast } from "~/shell/toast";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import { isApiError } from "~/api/errors";
import type { ProjectMemberView } from "~/api/generated/types";
import { useApiMutation } from "~/auth/mutation";
import { useMembership, useSession } from "~/auth/session";
import { userStateLabel } from "~/format/labels";
import { projectMemberRightsQuery } from "~/api/queries/rights";
import { AccessView } from "~/kaeso/access-view";
import { AuditLinks } from "~/kaeso/audit-links";
import { useCatalogue } from "~/kaeso/catalogue";
import { asGrant, grantUnchanged, sameGrant, type Grant } from "~/kaeso/grant";
import { LimitsSection } from "~/kaeso/limits-section";
import { ModelAccessSection } from "~/kaeso/model-access-section";
import { ToolAccessSection } from "~/kaeso/tool-access-section";
import { GrantEditor } from "~/kaeso/rights-editor";
import { holdsAll, rolesOfScope, useRoles } from "~/kaeso/roles";
import { useRememberRecent } from "~/shell/recent";
import { useProjectRights } from "~/auth/rights";
import { useProjectGiver } from "~/auth/givers";
import { useNeedsRight } from "~/auth/needs-right";
import { SheetLinks } from "~/kaeso/sheet-links";
import { t } from "~/i18n";
import { leaveUnsaved, useUnsaved } from "~/kaeso/unsaved";
import { common } from "~/i18n/common";
import { MemberTokenRequests } from "./member-token-requests";
import { CreateKeyDialog } from "~/kaeso/create-key-flow";
import { ProvisionedKeys } from "~/kaeso/key-provisions";

const memberQuery = (org: string, project: string, user: string) => ({
  queryKey: ["orgs", org, "projects", project, "members", "one", user],
  queryFn: async (): Promise<ProjectMemberView> =>
    data(await api.GET("/platform/v1/orgs/{org}/projects/{project}/members/{user}", { params: { path: { org, project, user } } })),
});

export function MemberSheet({ org, project, userId, onClose }: { org: string; project: string; userId: string | undefined; onClose: () => void }) {
  const member = useQuery({ ...memberQuery(org, project, userId ?? ""), enabled: !!userId });
  return (
    <Sheet
      open={!!userId}
      onOpenChange={(o) => !o && onClose()}
      modal={false}
      size="md"
      title={member.data?.user.name ?? t("project.members.member", "Member")}
    >
      {userId && <MemberBody key={userId} org={org} project={project} userId={userId} onClose={onClose} />}
    </Sheet>
  );
}

const membersKey = (org: string, project: string) => ["orgs", org, "projects", project, "members"];

function MemberBody({ org, project, userId, onClose }: { org: string; project: string; userId: string; onClose: () => void }) {
  const needs = useNeedsRight(org, project);
  const session = useSession();
  const rights = useProjectRights(org, project);
  const giver = useProjectGiver(org, project);
  const membership = useMembership(org);
  const cat = useCatalogue(org);
  const roles = useRoles(org);
  const member = useQuery(memberQuery(org, project, userId));
  const access = useQuery(projectMemberRightsQuery(org, project, userId));
  useRememberRecent(
    member.data ? { kind: "member", id: userId, label: member.data.user.name, href: `/orgs/${org}/projects/${project}/members?member=${userId}` } : null,
  );
  const [grant, setGrant] = useState<Grant | null>(null);
  const unsaved = useUnsaved(!!grant && !!member.data && !sameGrant(grant, asGrant(member.data.grant)), "member");
  const [removing, setRemoving] = useState(false);
  const [creatingKey, setCreatingKey] = useState(false);

  const save = useApiMutation({
    mutationFn: async (g: Grant) =>
      data(await api.PATCH("/platform/v1/orgs/{org}/projects/{project}/members/{user}", { params: { path: { org, project, user: userId } }, body: g })),
    invalidates: [membersKey(org, project), ["project-rights"]],
    onSuccess: (m) => {
      setGrant(null);
      toast.success(t("project.members.roleSaved", "{name} is {role} in this project now", { name: m.user.name, role: m.grant.role.name }));
    },
  });
  const self = userId === session.user.id;

  if (member.isPending || access.isPending || !cat || !roles) return <Skeleton announce shape="fields" />;
  if (member.isError) {
    return isApiError(member.error) && member.error.type === "not_found" ? (
      <Empty
        size="md"
        icon={icons.members}
        title={t("project.members.notFound", "This member doesn't exist or was removed.")}
        actions={<Button onClick={onClose}>{t("project.members.back", "Back to members")}</Button>}
      />
    ) : (
      <LoadFailed size="md" query={member} title={t("project.members.loadFailed", "Couldn't load this member.")} />
    );
  }
  const m = member.data;
  const peer = membership?.role.id === "owner" || holdsAll(rights, m.grant.rights);
  const why = (right: string): string | undefined =>
    !rights.has(right)
      ? needs(right)
      : !peer && !self
        ? t("project.members.peerRule", "{name} holds rights here you don't hold, so you can't change them", { name: m.user.name })
        : undefined;
  const current = asGrant(m.grant);
  const editing = grant ?? current;
  const changed = !!grant && !sameGrant(grant, current);
  const readOnly = why("project.members.rights.update");
  const fromGroups = !m.own_role ? t("project.members.onlyGroups", "Their groups make them a member here; change the groups instead") : undefined;
  const removeReason = why("project.members.remove") ?? fromGroups;

  return (
    <div className="flex flex-col gap-32">
      {unsaved.confirm}
      <KeyValue
        items={[
          { label: common.email(), value: m.user.email ?? common.none(), ...(m.user.email ? { copy: m.user.email } : {}) },
          { label: t("project.members.joined", "Joined"), value: formatDate(m.joined_at) },
          ...(m.user.state !== "active" ? [{ label: t("project.members.account", "Account"), value: userStateLabel(m.user.state) }] : []),
        ]}
      />
      <SheetLinks
        org={org}
        project={project}
        requests={{ member: `user:${m.user.id}` }}
        more={
          rights.has("keys.all.view") && (
            <>
              <Button
                size="sm"
                variant="ghost"
                leadingIcon={icons.key}
                href={`/orgs/${org}/projects/${project}/keys?owner=${encodeURIComponent(`user:${m.user.id}`)}`}
              >
                {t("project.members.theirKeys", "Their keys")}
              </Button>
              {rights.has("keys.all.create") && !self && m.user.state === "active" && (
                <Button size="sm" variant="ghost" leadingIcon={icons.add} onClick={() => setCreatingKey(true)}>
                  {t("project.members.createKey", "Create key")}
                </Button>
              )}
            </>
          )
        }
      />
      {!self && <ProvisionedKeys org={org} project={project} user={m.user.id} />}
      <MemberTokenRequests org={org} project={project} user={userId} />
      <Section title={common.role()} description={t("project.members.roleHint", "What they can do in this project.")} spacing="none">
        <div className="flex flex-col gap-12">
          {m.grant.group_rights.length > 0 && (
            <Text variant="small" tone="secondary">
              {m.own_role
                ? t("project.members.alsoGroups", "Their groups add to this role here; see Members › Groups.")
                : t("project.members.groupsOnly", "Only their groups make them a member here; see Members › Groups.")}
            </Text>
          )}
          {m.own_role && (
            <GrantEditor
              cat={cat}
              scope="project"
              roles={rolesOfScope(roles, "project")}
              value={editing}
              onChange={setGrant}
              giver={giver}
              readOnly={readOnly}
            />
          )}
          {m.own_role && (
            <div className="flex gap-8">
              <Button
                size="sm"
                variant="primary"
                disabled={!changed}
                {...(changed ? {} : { disabledReason: readOnly ?? grantUnchanged() })}
                loading={save.isPending}
                onClick={() => grant && save.mutate(grant)}
              >
                {t("project.members.saveRole", "Save role")}
              </Button>
              <Button size="sm" disabled={!changed} {...(changed ? {} : { disabledReason: readOnly ?? grantUnchanged() })} onClick={() => setGrant(null)}>
                {common.cancel()}
              </Button>
            </div>
          )}
        </div>
      </Section>
      <Section
        title={t("project.members.access", "Access")}
        description={t("project.members.accessHint", "Every right they hold here, and the role or right it comes from.")}
        spacing="none"
      >
        <AccessView
          cat={cat}
          scope="project"
          rights={access.data?.rights}
          label={t("project.members.rightsLabel", "{name}'s rights in this project", { name: m.user.name })}
        />
      </Section>
      {rights.has("limits.view") && (
        <ModelAccessSection org={org} project={project} subject={{ kind: "user", id: m.user.id }} canEdit={rights.has("limits.manage")} />
      )}
      {rights.has("tools.view") && <ToolAccessSection org={org} project={project} subject={{ principal: m.user.id }} canEdit={rights.has("tools.manage")} />}
      {rights.has("limits.view") && (
        <LimitsSection
          org={org}
          project={project}
          filter={{ user: m.user.id }}
          target={{ level: "member", user: m.user.id }}
          canEdit={rights.has("limits.manage")}
          empty={t("project.members.noLimits", "No limits on this member; the project's limits apply.")}
        />
      )}
      {rights.has("project.audit_log.view") && <AuditLinks log={`/orgs/${org}/projects/${project}/audit-log`} user={m.user.id} />}
      {(self || rights.has("project.members.remove")) && (
        <Section title={self ? t("project.members.leaveThis", "Leave this project") : t("project.members.remove", "Remove from project")} spacing="none">
          <div className="flex">
            <Button
              variant="danger-secondary"
              size="sm"
              disabled={!!removeReason}
              {...(removeReason ? { disabledReason: removeReason } : {})}
              onClick={() => setRemoving(true)}
            >
              {self ? t("project.members.leave", "Leave project") : t("project.members.remove", "Remove from project")}
            </Button>
          </div>
        </Section>
      )}
      <CreateKeyDialog
        org={org}
        project={project}
        open={creatingKey}
        onClose={() => setCreatingKey(false)}
        fixedMember={{ id: m.user.id, name: m.user.name }}
      />
      <DialogScope open={removing}>
        <RemoveMemberDialog
          org={org}
          project={project}
          member={m}
          self={self}
          onRemoved={() => leaveUnsaved(onClose)}
          open={removing}
          onOpenChange={setRemoving}
        />
      </DialogScope>
    </div>
  );
}

function RemoveMemberDialog({
  org,
  project,
  member,
  self,
  onRemoved,
  open,
  onOpenChange,
}: {
  org: string;
  project: string;
  member: ProjectMemberView;
  self: boolean;
  onRemoved: () => void;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const navigate = useNavigate();
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/members/{user}", { params: { path: { org, project, user: member.user.id } } });
    },
    invalidates: [membersKey(org, project), ["orgs", org, "projects", project, "keys"], ...(self ? [["me", "memberships"], ["project-rights"]] : [])],
    onSuccess: () => {
      if (self) {
        toast(t("project.members.left", "You left the project"));
        void leaveUnsaved(() => navigate({ to: "/orgs/$org", params: { org } }));
        return;
      }
      toast(t("project.members.removed", "{name} removed from the project", { name: member.user.name }));
      onRemoved();
    },
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="danger"
      title={
        self
          ? t("project.members.leaveTitle", "Leave this project?")
          : t("project.members.removeTitle", "Remove {name} from the project?", { name: member.user.name })
      }
      description={t("project.members.removeHint", "Their keys in this project are archived and stop authenticating; they stay in the organization.")}
      confirmLabel={self ? t("project.members.leave", "Leave project") : t("project.members.remove", "Remove from project")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
