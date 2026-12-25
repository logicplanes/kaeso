import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { AppFrame, Avatar, Badge, Button, Empty, FilterRow, Input, List, Select, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { ProjectMemberView } from "~/api/generated/types";
import { projectMembersQuery } from "~/api/queries/members";
import { useSession } from "~/auth/session";
import { userStateLabel } from "~/format/labels";
import { grantLabel } from "~/kaeso/grant";
import { rolesOfScope, useRoles } from "~/kaeso/roles";
import { usePageCreateAction } from "~/shell/create-action";
import { ProjectHeader } from "~/shell/project-header";
import { lazyModule } from "@logicplanes/kaeso-ui/utils";
import { Reach, onPress } from "~/shell/on-press";
import { MemberBody, MemberSheet } from "./member-sheet";
import { LoadFailed } from "~/features/org/load-failed";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { phoneLines } from "~/kaeso/two-lines";
import { usePhone } from "~/shell/use-phone";
import { compareNames } from "~/format/collate";
import { common } from "~/i18n/common";
import { partyText } from "~/kaeso/party";
import { patchSearch, type SearchPatch } from "~/search";

const AddMemberDialog = onPress(
  lazyModule(() => import("./add-member-dialog"), { base: () => import.meta.url }),
  (m) => m.AddMemberDialog,
);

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

  const opening = AddMemberDialog.useWaiting();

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
            <Reach opens={[AddMemberDialog]}>
              <Button size="sm" variant="primary" leadingIcon={icons.add} loading={opening} onClick={() => setAdding(true)}>
                {t("project.members.add", "Add member")}
              </Button>
            </Reach>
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
          <Reach opens={[MemberBody]}>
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
          </Reach>
        )}
      </AppFrame.Body>
      <MemberSheet org={org} project={project} userId={search.member} onClose={() => setSearch({ member: undefined })} />
      {adding && <AddMemberDialog org={org} project={project} existing={new Set(list.map((m) => m.user.id))} onClose={() => setAdding(false)} />}
    </>
  );
}
