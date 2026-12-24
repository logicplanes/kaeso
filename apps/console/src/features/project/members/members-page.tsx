import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Avatar, Badge, Button, Combobox, Dialog, Empty, FilterRow, Input, List, Select, Text, icons } from "@logicplanes/kaeso-ui";
import { toast } from "~/shell/toast";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { ProjectMemberView } from "~/api/generated/types";
import { projectMembersQuery } from "~/api/queries/members";
import { orgMembersQuery } from "~/api/queries/orgs";
import { useApiMutation } from "~/auth/mutation";
import { useOrgRights, useSession } from "~/auth/session";
import { userStateLabel } from "~/format/labels";
import { useCatalogue } from "~/kaeso/catalogue";
import { grantLabel, type Grant } from "~/kaeso/grant";
import { GrantEditor } from "~/kaeso/rights-editor";
import { rolesOfScope, useRoles } from "~/kaeso/roles";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { MemberSheet } from "./member-sheet";
import { LoadFailed } from "~/features/org/load-failed";
import { useProjectRights } from "~/auth/rights";
import { useProjectGiver } from "~/auth/givers";
import { useNeedsRight } from "~/auth/needs-right";
import { t } from "~/i18n";
import { phoneLines } from "~/kaeso/two-lines";
import { useEdited } from "~/kaeso/unsaved";
import { usePhone } from "~/shell/use-phone";
import { compareNames } from "~/format/collate";
import { common } from "~/i18n/common";
import { partyText } from "~/kaeso/party";
import { patchSearch, type SearchPatch } from "~/search";

export type MembersSearch = { member?: string; role?: string; add?: boolean };

export function MembersPage({ org, project, search }: { org: string; project: string; search: MembersSearch }) {
  const phone = usePhone();
  const navigate = useNavigate();
  const session = useSession();
  const rights = useProjectRights(org, project);
  const members = useQuery(projectMembersQuery(org, project));
  const [adding, setAdding] = useState(!!search.add);
  const canAdd = rights.has("project.members.add");
  usePageCreateAction(canAdd ? { label: t("project.members.add", "Add member"), run: () => setAdding(true) } : null);

  const setSearch = (patch: SearchPatch<MembersSearch>) => {
    void navigate({ to: "/orgs/$org/projects/$project/members", params: { org, project }, search: patchSearch(search, patch, ["add"]), replace: true });
  };

  const roles = rolesOfScope(useRoles(org), "project");
  const [query, setQuery] = useState("");
  const words = query.trim().toLocaleLowerCase();
  const clearFilters = () => {
    setQuery("");
    setSearch({ role: undefined });
  };
  const list = useMemo(() => [...(members.data ?? [])].sort((a, b) => compareNames(a.user.name, b.user.name)), [members.data]);
  const shown = list.filter(
    (m) =>
      (!search.role || m.grant.role.id === search.role) &&
      (!words || m.user.name.toLocaleLowerCase().includes(words) || !!m.user.email?.toLocaleLowerCase().includes(words)),
  );
  const items = shown.map((m: ProjectMemberView) => ({
    id: m.user.id,
    textValue: m.user.name,
    title: phoneLines(phone, partyText({ name: m.user.name, you: m.user.id === session.user.id })),
    subtitle: m.user.email ?? undefined,
    leading: <Avatar name={m.user.name} {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} size={32} decorative />,
    meta: (
      <span className="flex min-w-0 items-center gap-8">
        {m.user.state !== "active" && <Badge tone={m.user.state === "deleted" ? "neutral" : "warning"}>{userStateLabel(m.user.state)}</Badge>}
        <Badge shrink>{grantLabel(m.grant)}</Badge>
      </span>
    ),
    date: formatDate(m.joined_at),
  }));

  return (
    <>
      <ProjectHeader
        org={org}
        project={project}
        page={common.members()}
        path="members"
        actions={
          canAdd ? (
            <Button size="sm" variant="primary" leadingIcon={icons.add} onClick={() => setAdding(true)}>
              {t("project.members.add", "Add member")}
            </Button>
          ) : null
        }
      />
      <AppFrame.Body padding="list">
        <FilterRow>
          <Select
            aria-label={common.role()}
            size="sm"
            value={search.role ?? "all"}
            onValueChange={(v) => setSearch({ role: v === "all" ? undefined : v })}
            options={[
              { value: "all", label: t("org.members.everyRole", "Every role") },
              ...roles.map((r) => ({ value: r.id, label: r.name, textValue: r.name })),
              ...(search.role && !roles.some((r) => r.id === search.role) ? [{ value: search.role, label: search.role }] : []),
            ]}
          />
          <div className="min-w-0 flex-1 basis-160 sm:w-240 sm:flex-none">
            <Input
              type="search"
              size="sm"
              aria-label={t("org.members.search", "Search members")}
              placeholder={t("org.members.nameOrEmail", "Name or email")}
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onClear={() => setQuery("")}
            />
          </div>
        </FilterRow>
        {members.isError ? (
          <LoadFailed query={members} title={t("project.members.listFailed", "The members couldn't load")} size="md" />
        ) : (
          <List
            density="comfortable"
            aria-label={common.members()}
            items={items}
            loading={members.isPending}
            onOpen={(item) => setSearch({ member: item.id })}
            ghost={{ leading: true, meta: 1 }}
            empty={
              list.length === 0 ? (
                <Empty
                  title={t("project.members.none", "No members")}
                  description={t("project.members.noneHint", "Add organization members to give them rights in this project.")}
                />
              ) : search.role ? (
                <Empty
                  title={t("project.members.noneMatch", "No members match these filters")}
                  description={t("project.members.noneMatchHint", "Choose another role or clear the search to see more members.")}
                  actions={<Button onClick={clearFilters}>{t("project.members.clearFilters", "Clear filters")}</Button>}
                />
              ) : (
                <Empty
                  title={t("project.members.noneForSearch", "No members match “{query}”", { query: query.trim() })}
                  description={t("project.members.noneForSearchHint", "Search by another name or email address.")}
                  actions={<Button onClick={clearFilters}>{t("project.members.clearSearch", "Clear search")}</Button>}
                />
              )
            }
          />
        )}
      </AppFrame.Body>
      <MemberSheet org={org} project={project} userId={search.member} onClose={() => setSearch({ member: undefined })} />
      {adding && <AddMemberDialog org={org} project={project} existing={new Set(list.map((m) => m.user.id))} onClose={() => setAdding(false)} />}
    </>
  );
}

function AddMemberDialog({ org, project, existing, onClose }: { org: string; project: string; existing: Set<string>; onClose: () => void }) {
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
