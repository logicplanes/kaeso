import { createFileRoute } from "@tanstack/react-router";
import { inTime } from "~/api/in-time";
import { invitesQuery } from "~/api/queries/orgs";
import { loadedOrgRights } from "~/auth/session";
import { GroupBody } from "~/features/org/group-sheet";
import { MemberBody } from "~/features/org/member-sheet";
import { OrgMembersPage, type OrgMembersSearch } from "~/features/org/members-page";

const membersSearch = (s: Record<string, unknown>): OrgMembersSearch => ({
  ...(s.tab === "groups" || s.tab === "invites" || s.tab === "roles" ? { tab: s.tab } : {}),
  ...(typeof s.member === "string" ? { member: s.member } : {}),
  ...(typeof s.group === "string" ? { group: s.group } : {}),
  ...(typeof s.role === "string" ? { role: s.role } : typeof s.preset === "string" ? { role: s.preset } : {}),
  ...(s.invite === true || s.invite === "true" ? { invite: true } : {}),
  ...(s.create === true || s.create === "true" ? { create: true } : {}),
});

export const Route = createFileRoute("/_app/settings/orgs/$org/members")({
  validateSearch: membersSearch,
  loader: async ({ location, context: { queryClient }, params: { org } }) => {
    const { member, group } = membersSearch(location.search);
    if (member) MemberBody.preload();
    if (group) GroupBody.preload();
    // Its number stands on a tab with another behind it, which would move when it came later.
    if (loadedOrgRights(queryClient, org).has("members.view")) await inTime(queryClient, { ...invitesQuery(org, true), retry: false });
  },
  component: Members,
});

function Members() {
  return <OrgMembersPage org={Route.useParams().org} search={Route.useSearch({ select: membersSearch, structuralSharing: true })} />;
}
