import { useSyncExternalStore } from "react";
import type { MemberRights, MemberUser, RoleRef, RoleView, WhoAmI } from "~/api/generated/types";

export interface ViewAs {
  org: string;
  kind: "member" | "role";
  id: string;
  name: string;
  person?: Pick<MemberUser, "name" | "email" | "avatar_url">;
  role: RoleRef;
  rights: readonly string[];
  everyProject: readonly string[];
  projects: ReadonlyMap<string, readonly string[]>;
}

let current: ViewAs | null = null;
const listeners = new Set<() => void>();

export const viewingAs = (): ViewAs | null => current;

export function setViewAs(next: ViewAs | null): void {
  current = next;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export const useViewAs = (): ViewAs | null => useSyncExternalStore(subscribe, viewingAs, viewingAs);

export function viewAsMember(org: string, person: MemberUser, held: MemberRights): ViewAs {
  return {
    org,
    kind: "member",
    id: held.user_id,
    name: person.name,
    person: { name: person.name, email: person.email ?? null, avatar_url: person.avatar_url ?? null },
    role: held.org.role,
    rights: held.org.rights.map((r) => r.right),
    everyProject: held.every_project.map((r) => r.right),
    projects: new Map(held.projects.map((p) => [p.project.id, p.rights.map((r) => r.right)])),
  };
}

export function viewAsRole(org: string, role: RoleView): ViewAs {
  return {
    org,
    kind: "role",
    id: role.id,
    name: role.name,
    role: { id: role.id, kind: role.kind, name: role.name },
    rights: role.rights,
    everyProject: role.project_rights,
    projects: new Map(),
  };
}

export function sessionAs(session: WhoAmI, view: ViewAs | null = current): WhoAmI {
  if (!view) return session;
  return {
    ...session,
    user: { ...session.user, ...(view.person ? { ...view.person, id: view.id } : {}), is_instance_admin: false },
    can_administer_instance: false,
    can_create_orgs: false,
    memberships: session.memberships
      .filter((m) => m.org_id === view.org)
      .map((m) => ({ ...m, role: view.role, preset: null, rights: [...view.rights], project_rights: [...view.everyProject], can_mint_platform_keys: false })),
  };
}

// The gateway's `org_reach` and its project list's `see_all` (crates/kaeso-core/src/rights/mod.rs): organization rights that reach into projects.
function orgReach(view: ViewAs): string[] {
  const archives = view.rights.includes("projects.archive.any");
  return [...(archives || view.rights.includes("projects.view.all") ? ["project.view"] : []), ...(archives ? ["project.archive"] : [])];
}

const seesEveryProject = (view: ViewAs): boolean => view.rights.includes("projects.view.all") || view.everyProject.includes("project.view");

export function projectRightsAs(org: string, project: string, view: ViewAs | null = current): { rights: ReadonlySet<string>; member: boolean } | null {
  if (!view || view.org !== org) return null;
  const own = view.projects.get(project);
  return {
    rights: new Set([...view.everyProject, ...orgReach(view), ...(own ?? [])]),
    member: own !== undefined,
  };
}

export function projectsAs<T extends { id: string }>(org: string, projects: T[], view: ViewAs | null = current): T[] {
  if (!view || view.org !== org || seesEveryProject(view)) return projects;
  return projects.filter((p) => view.projects.has(p.id));
}
