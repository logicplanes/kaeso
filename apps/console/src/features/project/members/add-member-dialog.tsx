import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Avatar, Button, Combobox, Dialog, Text } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { orgMembersQuery } from "~/api/queries/orgs";
import { useProjectGiver } from "~/auth/givers";
import { useApiMutation } from "~/auth/mutation";
import { useNeedsRight } from "~/auth/needs-right";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { common } from "~/i18n/common";
import { useCatalogue } from "~/kaeso/catalogue";
import type { Grant } from "~/kaeso/grant";
import { GrantEditor } from "~/kaeso/rights-editor";
import { rolesOfScope, useRoles } from "~/kaeso/roles";
import { useEdited } from "~/kaeso/unsaved";
import { toast } from "~/shell/toast";

export function AddMemberDialog({ org, project, existing, onClose }: { org: string; project: string; existing: Set<string>; onClose: () => void }) {
  const orgRights = useOrgRights(org);
  const needs = useNeedsRight(org, project);
  const giver = useProjectGiver(org, project);
  const cat = useCatalogue(org);
  const roles = useRoles(org);
  const orgMembers = useQuery({ ...orgMembersQuery(org), enabled: orgRights.has("members.view") });
  const [user, setUser] = useState<string | null>(null);
  const [grant, setGrant] = useState<Grant>({ role: "developer", rights_added: [], rights_removed: [] });
  const unsaved = useEdited([user, grant]);
  const candidates = (orgMembers.data ?? []).filter((m) => !existing.has(m.user.id) && m.user.state === "active");

  const add = useApiMutation({
    mutationFn: async (userId: string) =>
      data(await api.POST("/platform/v1/orgs/{org}/projects/{project}/members", { params: { path: { org, project } }, body: { user_id: userId, ...grant } })),
    // Adding yourself makes you a member: what you may do here and which models your keys may hold change with it.
    invalidates: [["orgs", org, "projects", project, "members"], ["project-rights"]],
    onSuccess: (m) => {
      toast(t("project.members.added", "{name} added to the project", { name: m.user.name }));
      onClose();
    },
  });

  const submit = () => user && add.mutate(user);

  return (
    <Dialog
      busy={add.isPending}
      open
      onOpenChange={(o) => !o && onClose()}
      unsaved={unsaved}
      size="md"
      title={t("project.members.add", "Add member")}
      description={t("project.members.addHint", "Add someone who is already in the organization; invite others to the organization first.")}
      onSubmit={submit}
      footer={
        <>
          <Dialog.Close>
            <Button>{common.cancel()}</Button>
          </Dialog.Close>
          <Button
            variant="primary"
            disabled={!user}
            {...(user ? {} : { disabledReason: t("project.members.chooseFirst", "Choose someone to add first.") })}
            loading={add.isPending}
            onClick={submit}
          >
            {t("project.members.add", "Add member")}
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-20">
        {!orgRights.has("members.view") ? (
          <Text variant="small" tone="secondary">
            {t("project.members.needsOrgMembers", "Choosing a member means seeing the organization's members. {reason}", { reason: needs("members.view") })}
          </Text>
        ) : !orgMembers.isPending && !candidates.length ? (
          <Text variant="small" tone="secondary">
            {t("project.members.allIn", "Every member is in this project")}
          </Text>
        ) : (
          <Combobox
            label={t("project.members.member", "Member")}
            placeholder={orgMembers.isPending ? t("project.members.loading", "Loading members…") : t("project.members.choose", "Choose a member")}
            options={candidates.map((m) => ({
              value: m.user.id,
              label: m.user.name,
              description: m.user.email ?? undefined,
              leading: <Avatar name={m.user.name} {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} size={20} decorative />,
            }))}
            value={user}
            onValueChange={(v: string | null) => setUser(v)}
            disabled={!candidates.length}
          />
        )}
        <GrantEditor cat={cat} scope="project" roles={rolesOfScope(roles, "project")} value={grant} onChange={setGrant} giver={giver} labelled />
      </div>
    </Dialog>
  );
}
