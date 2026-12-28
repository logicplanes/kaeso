import { useMemo, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Avatar, Badge, Button, Empty, List, Select, Tabs, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { invitesQuery, orgMembersQuery } from "~/api/queries/orgs";
import { useMembership, useOrgRights, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { compareNames } from "~/format/collate";
import { common } from "~/i18n/common";
import { userStateLabel } from "~/format/labels";
import { grantLabel } from "~/kaeso/grant";
import { rolesOfScope, useRoles } from "~/kaeso/roles";
import { GroupsPanel } from "./groups-panel";
import { InvitesPanel } from "./invites-panel";
import { CreateGroupDialog, InviteDialog, RoleDialog } from "./member-parts";
import { emptyDraft, type RoleDraft } from "./role-draft";
import { RolesPanel } from "./roles-page";
import { MemberBody, OrgMemberSheet } from "./member-sheet";
import { usePhone } from "~/shell/use-phone";
import { phoneLines } from "~/kaeso/two-lines";
import { usePageCreateAction } from "~/shell/create-action";
import { INSIDE_REACH, Reach, useReach } from "~/shell/on-press";
import { LoadFailed } from "./load-failed";
import { OrgPage } from "./org-page";
import { PageFilters } from "~/shell/settings-page";
import { patchSearch, type SearchPatch } from "~/search";

type OrgMembersTab = "members" | "groups" | "invites" | "roles";
export type OrgMembersSearch = { tab?: "groups" | "invites" | "roles"; member?: string; group?: string; role?: string; invite?: boolean; create?: boolean };

export function OrgMembersPage({ org, search }: { org: string; search: OrgMembersSearch }) {
  const navigate = useNavigate();
  const rights = useOrgRights(org);
  const [inviting, setInviting] = useState(!!search.invite);
  const tab: OrgMembersTab = search.tab ?? "members";
  const roles = tab === "roles";
  const groups = tab === "groups";
  // Someone just invited is under another tab, whose number says so.
  const invited = useQuery({ ...invitesQuery(org, true), enabled: rights.has("members.view"), meta: { quiet: true } }).data?.length;
  const [draft, setDraft] = useState<RoleDraft | null>(search.create && roles ? emptyDraft : null);
  const [creatingGroup, setCreatingGroup] = useState(!!search.create && groups);
  const right = roles ? "roles.manage" : groups ? "members.rights.update" : "members.invite";
  const can = rights.has(right);
  const run = () => (roles ? setDraft(emptyDraft) : groups ? setCreatingGroup(true) : setInviting(true));
  const createLabel = roles
    ? t("org.roles.create", "Create role")
    : groups
      ? t("org.groups.create", "Create group")
      : t("org.members.invite", "Invite members");
  usePageCreateAction(can ? { label: createLabel, run } : null);
  const creates = roles ? RoleDialog : groups ? CreateGroupDialog : InviteDialog;
  // Not a `Reach` around the button: a narrow row of filters draws the button itself anew, as its icon alone.
  const reach = useReach(can ? [creates] : []);
  const opening = [InviteDialog.useWaiting(), CreateGroupDialog.useWaiting(), RoleDialog.useWaiting()].some(Boolean);

  const setSearch = (patch: SearchPatch<OrgMembersSearch>) => {
    void navigate({ to: "/settings/orgs/$org/members", params: { org }, search: patchSearch(search, patch, ["invite", "create"]), replace: true });
  };

  return (
    <OrgPage
      org={org}
      title={common.members()}
      hidden={t("org.members.hidden", "You can't see the members here")}
      right="members.view"
      actions={
        can ? (
          <Button size="sm" variant="primary" leadingIcon={icons.add} loading={opening} onClick={run} {...reach}>
            {createLabel}
          </Button>
        ) : null
      }
    >
      <Tabs
        className="beside:mt-16"
        value={tab}
        onValueChange={(next) =>
          void navigate({
            to: "/settings/orgs/$org/members",
            params: { org },
            search: next === "groups" || next === "invites" || next === "roles" ? { tab: next } : {},
            replace: true,
          })
        }
      >
        <Tabs.List aria-label={t("org.members.people", "People")}>
          <Tabs.Tab value="members">{common.members()}</Tabs.Tab>
          <Tabs.Tab value="groups">{t("org.groups.title", "Groups")}</Tabs.Tab>
          <Tabs.Tab value="invites" {...(invited ? { count: invited } : {})}>
            {t("org.members.invites", "Invites")}
          </Tabs.Tab>
          <Tabs.Tab value="roles">{t("org.members.roles", "Roles")}</Tabs.Tab>
        </Tabs.List>
        <Tabs.Panel value="members">
          <MembersPanel org={org} member={search.member} role={search.role} onRole={(role) => setSearch({ role })} onOpen={(member) => setSearch({ member })} />
        </Tabs.Panel>
        <Tabs.Panel value="groups">
          <GroupsPanel
            org={org}
            group={groups ? search.group : undefined}
            onGroup={(group) => setSearch({ group })}
            creating={creatingGroup}
            onCreating={(next) => {
              setCreatingGroup(next);
              if (!next && search.create) setSearch({});
            }}
          />
        </Tabs.Panel>
        <Tabs.Panel value="invites">
          <InvitesPanel org={org} />
        </Tabs.Panel>
        <Tabs.Panel value="roles">
          <RolesPanel
            org={org}
            role={roles ? search.role : undefined}
            onRole={(role) => setSearch({ role })}
            draft={draft}
            onDraft={(next) => {
              setDraft(next);
              if (!next && search.create) setSearch({});
            }}
          />
        </Tabs.Panel>
      </Tabs>
      <OrgMemberSheet org={org} userId={search.member} onClose={() => setSearch({ member: undefined })} />
      {inviting && (
        <InviteDialog
          org={org}
          onClose={() => {
            setInviting(false);
            if (search.invite) setSearch({});
          }}
        />
      )}
    </OrgPage>
  );
}

function MembersPanel({
  org,
  role,
  onRole,
  member,
  onOpen,
}: {
  org: string;
  role: string | undefined;
  onRole: (role: string | undefined) => void;
  member: string | undefined;
  onOpen: (member: string) => void;
}) {
  const session = useSession();
  const withSso = !!useMembership(org)?.sso;
  const rights = useOrgRights(org);
  const members = useQuery({ ...orgMembersQuery(org), enabled: rights.has("members.view") });
  const roles = rolesOfScope(useRoles(org), "org");
  const [query, setQuery] = useState("");
  const words = query.trim().toLocaleLowerCase();
  const list = useMemo(
    () =>
      [...(members.data ?? [])]
        .filter((m) => !role || m.grant.role.id === role)
        .filter((m) => !words || m.user.name.toLocaleLowerCase().includes(words) || !!m.user.email?.toLocaleLowerCase().includes(words))
        .sort((a, b) => compareNames(a.user.name, b.user.name)),
    [members.data, role, words],
  );
  const phone = usePhone();
  const items = list.map((m) => ({
    id: m.user.id,
    textValue: m.user.name,
    title: phoneLines(phone, m.user.id === session.user.id ? t("org.nameYou", "{name} (you)", { name: m.user.name }) : m.user.name),
    subtitle: m.user.email ?? undefined,
    leading: <Avatar name={m.user.name} {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} size={32} decorative />,
    meta: (
      <>
        {m.user.state !== "active" && <Badge tone={m.user.state === "deleted" ? "neutral" : "warning"}>{userStateLabel(m.user.state)}</Badge>}
        {withSso && !m.managed && <Badge>{t("org.members.guest", "Guest")}</Badge>}
        <Badge shrink>{grantLabel(m.grant)}</Badge>
      </>
    ),
    date: phone ? formatDate(m.joined_at) : t("org.members.joined", "Joined {date}", { date: formatDate(m.joined_at) }),
  }));

  return (
    <>
      <PageFilters>
        <Toolbar.Search
          aria-label={t("org.members.search", "Search members")}
          placeholder={t("org.members.nameOrEmail", "Name or email")}
          value={query}
          onValueChange={setQuery}
        />
        <Select
          aria-label={common.role()}
          size="sm"
          value={role ?? "all"}
          onValueChange={(v) => onRole(v === "all" ? undefined : v)}
          options={[
            { value: "all", label: t("org.members.everyRole", "Every role") },
            ...roles.map((r) => ({
              value: r.id,
              label: r.name,
              textValue: r.name,
              ...(roles.some((x) => x.kind === "custom")
                ? { group: r.kind === "custom" ? t("org.members.customRoles", "Custom roles") : t("org.members.builtInRoles", "Built-in roles") }
                : {}),
            })),
            ...(role && !roles.some((r) => r.id === role) ? [{ value: role, label: role }] : []),
          ]}
        />
      </PageFilters>
      <Reach opens={[MemberBody]}>
        <List
          className={INSIDE_REACH}
          density="comfortable"
          aria-label={common.members()}
          items={items}
          loading={members.isPending}
          ghost={!members.isError && { leading: true, meta: 1 }}
          activeRowId={member}
          onOpen={(item) => onOpen(item.id)}
          empty={
            members.isError ? (
              <LoadFailed query={members} title={t("org.members.loadFailed", "The members couldn't load")} size="md" />
            ) : words ? (
              <Empty
                title={t("org.members.noneMatch", "No members match “{query}”", { query: query.trim() })}
                description={t("org.members.searchAnother", "Search by another name or email address.")}
                actions={
                  <Button size="sm" onClick={() => setQuery("")}>
                    {t("org.members.clearSearch", "Clear search")}
                  </Button>
                }
              />
            ) : role ? (
              <Empty
                title={t("org.members.noneWithRole", "No members with the {role} role", { role: roles.find((r) => r.id === role)?.name ?? role })}
                description={t("org.members.noneWithRoleHint", "Choose another role, or every role, to see the others.")}
                actions={
                  <Button size="sm" onClick={() => onRole(undefined)}>
                    {t("org.members.clearFilters", "Clear filters")}
                  </Button>
                }
              />
            ) : (
              <Empty title={t("org.members.none", "No members")} />
            )
          }
        />
      </Reach>
    </>
  );
}
