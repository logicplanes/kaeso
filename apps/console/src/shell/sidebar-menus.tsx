import { useRef, useState, type ReactNode } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { AppSidebar, AppSidebarSectionAction, Avatar, Menu, Text, icons, type IconData } from "@logicplanes/kaeso-ui";
import { api } from "~/api/client";
import { isApiError } from "~/api/errors";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { toastApiError } from "~/api/toast-error";
import type { LegalLinksView } from "~/api/generated/types";
import { loadedProjectRights, useProjectRights } from "~/auth/rights";
import { useViewAs } from "~/auth/view-as";
import { everyProjectRights, projectRightsQuery, useMemberships, useOrgRights, useRequestLogs, useSession } from "~/auth/session";
import { useCreateAction } from "./create-action";
import { t } from "~/i18n";
import { deletionCaption } from "./org-switcher";
import { forgetUserData } from "~/auth/user-data";
import { anyLegalLink } from "./legal-links";
import { docsPage } from "~/format/docs";
import { desktopShell, switchInstance } from "./desktop";
import { ProjectPicture } from "~/kaeso/project-picture";
import { PROJECT_PAGES, orgPath, projectPath } from "./pages";
import { forgetRecent, pinRecent, useRecent, type RecentEntity, type RecentIcons } from "./recent";
import type { LeftPages, MarkedPages } from "./app-sidebar";
import { placeOf } from "./areas";
import { useLeftPages } from "./left-pages";
import { PagePending, RoutePending } from "./route-pending-load";
import { byUse, useRecentProjects } from "./project-list";
import { Marks } from "./marks";

export { PhoneMenu } from "./phone-menu";
import { copyLink } from "./copy-link";
import { pinProject } from "./pins";
import { samePage } from "./same-page";

// This file loads right after the shell, so the loading page is in before a page is slow enough to need it, and costs the
// first load nothing.
void Promise.allSettled([RoutePending.preload(), PagePending.preload()]);

// The dialog's host is among the shell's late listeners, which have loaded by the time a menu opens.
export const openFeedback = () => void import("./listeners").then((m) => m.openFeedback());

/** What the sidebar learns beside the page: which pages need the person, and which page each area was left on. */
export function Beside({
  org,
  project,
  marked,
  pathname,
  onMarks,
  onLeft,
}: {
  org: string;
  project: string | undefined;
  marked: string | undefined;
  pathname: string;
  onMarks: (marks: MarkedPages) => void;
  onLeft: (left: LeftPages) => void;
}) {
  useLeftPages(org, project, pathname, onLeft);
  return <Marks org={org} project={marked} onMarks={onMarks} />;
}

export function OrgMenu({ org, onCreate }: { org: string; onCreate: () => void }) {
  const session = useSession();
  const memberships = useMemberships();
  const navigate = useNavigate();
  return (
    <>
      {(memberships.length > 1 || session.can_create_orgs) && (
        <>
          <Menu.Group label={t("shell.organizations", "Organizations")}>
            <Menu.RadioGroup value={org} onValueChange={(next) => void navigate({ to: "/orgs/$org", params: { org: next } })}>
              {memberships.map((m) => (
                <Menu.RadioItem
                  key={m.org_id}
                  value={m.org_id}
                  closeOnClick
                  leading={<Avatar name={m.org_name} {...(m.org_avatar_url ? { src: m.org_avatar_url } : {})} kind="org" size={20} decorative />}
                  {...(m.org_state === "scheduled_for_deletion"
                    ? { description: deletionCaption(m.org_deletion_due_at), descriptionTone: "danger" as const }
                    : {})}
                >
                  {m.org_name}
                </Menu.RadioItem>
              ))}
            </Menu.RadioGroup>
            {session.can_create_orgs && (
              <Menu.Item icon={icons.add} onClick={onCreate}>
                {t("shell.createOrg", "Create organization")}
              </Menu.Item>
            )}
          </Menu.Group>
          <Menu.Separator />
        </>
      )}
      <Menu.LinkItem icon={icons.settings} href={`/settings/orgs/${org}/general`}>
        {t("shell.orgSettings", "Organization settings")}
      </Menu.LinkItem>
    </>
  );
}

export function AccountHead() {
  const { user } = useSession();
  return (
    <div className="flex min-w-0 items-center gap-10">
      <Avatar name={user.name} {...(user.avatar_url ? { src: user.avatar_url } : {})} size={32} decorative />
      <div className="flex min-w-0 flex-col">
        <Text weight="medium" truncate>
          {user.name}
        </Text>
        <Text variant="small" tone="secondary" truncate>
          {user.email}
        </Text>
      </div>
    </div>
  );
}

export function useSignOut(): () => Promise<void> {
  const navigate = useNavigate();
  const queryClient = useQueryClient();
  return async () => {
    try {
      await api.POST("/platform/v1/auth/logout");
    } catch (e) {
      if (!(isApiError(e) && e.status === 401)) {
        toastApiError(e);
        return;
      }
    }
    queryClient.clear();
    forgetUserData();
    await navigate({ to: "/sign-in", search: { done: "signed-out" } });
  };
}

export function AccountMenu({ onCreate }: { onCreate: () => void }) {
  const session = useSession();
  const memberships = useMemberships();

  const signOut = useSignOut();

  return (
    <>
      <Menu.LinkItem icon={icons.member} href="/settings/account/profile">
        {t("shell.account", "Account")}
      </Menu.LinkItem>
      {session.user.is_instance_admin && (
        <Menu.LinkItem icon={icons.instance} href="/settings/instance/general">
          {t("shell.instance", "Instance")}
        </Menu.LinkItem>
      )}
      {memberships.length === 0 && session.can_create_orgs && (
        <Menu.Item icon={icons.add} onClick={onCreate}>
          {t("shell.createOrg", "Create organization")}
        </Menu.Item>
      )}
      {session.feedback && (
        <Menu.Item icon={icons.mail} onClick={openFeedback}>
          {t("shell.feedback", "Send feedback")}
        </Menu.Item>
      )}
      {session.demo && (
        <Menu.LinkItem icon={icons.download} href={docsPage("/self-hosting/installation")} external>
          {t("shell.installKaeso", "Install Kaeso")}
        </Menu.LinkItem>
      )}
      <LegalMenuItems legal={session.legal} />
      <Menu.Separator />
      {desktopShell() && (
        <Menu.Item icon={icons.swap} onClick={switchInstance}>
          {t("shell.switchInstance", "Switch")}
        </Menu.Item>
      )}
      <Menu.Item icon={icons.signOut} onClick={() => void signOut()}>
        {t("shell.signOut", "Sign out")}
      </Menu.Item>
    </>
  );
}

function LegalMenuItems({ legal }: { legal: LegalLinksView }) {
  if (!anyLegalLink(legal)) return null;
  return (
    <>
      <Menu.Separator />
      {legal.imprint_url && (
        <Menu.LinkItem icon={icons.legal} href={legal.imprint_url} external>
          {t("shell.legal.imprint", "Legal notice")}
        </Menu.LinkItem>
      )}
      {legal.privacy_url && (
        <Menu.LinkItem icon={icons.security} href={legal.privacy_url} external>
          {t("shell.legal.privacy", "Privacy")}
        </Menu.LinkItem>
      )}
    </>
  );
}

export const RECENT_ICON: RecentIcons = {
  key: icons.key,
  model: icons.model,
  member: icons.member,
  "service-account": icons.serviceAccount,
  request: icons.requestLog,
};
const RECENT_SHOWN = 5;

/** What the person opened last, newest first: only where they are known to be allowed in, by rights the console already holds. */
export function useShownRecent(org: string, project?: string): RecentEntity[] {
  const session = useSession();
  const client = useQueryClient();
  const requestLogs = useRequestLogs();
  const viewAs = useViewAs();
  const recent = useRecent();
  if (viewAs) return [];
  const everywhere = everyProjectRights(session, org);
  return recent.filter((r) => {
    const [, , inOrg, , inProject, page] = r.href.split(/[/?]/);
    if (inOrg !== org || !inProject || (project && inProject !== project)) return false;
    const right = PROJECT_PAGES.find((p) => p.path === page)?.right;
    return !!right && (requestLogs || r.kind !== "request") && (everywhere.has(right) || loadedProjectRights(client, org, inProject).has(right));
  });
}

export function Recent({ org, project }: { org: string; project?: string }) {
  const shown = useShownRecent(org, project);
  if (!shown.length) return null;
  return (
    <AppSidebar.Section label={t("shell.palette.recent", "Recent")} id="recent">
      {[...shown.filter((r) => r.pinned), ...shown.filter((r) => !r.pinned).slice(0, RECENT_SHOWN)].map((r) => (
        <AppSidebar.Item
          key={`${r.kind}:${r.id}`}
          icon={RECENT_ICON[r.kind]}
          href={r.href}
          menu={
            <>
              <PinItem pinned={!!r.pinned} onPin={(pinned) => pinRecent(r, pinned)} />
              <CopyLinkItem href={r.href} />
              <Menu.Item icon={icons.close} onClick={() => forgetRecent(r)}>
                {t("shell.recentRemove", "Remove from Recent")}
              </Menu.Item>
            </>
          }
        >
          {r.label}
        </AppSidebar.Item>
      ))}
    </AppSidebar.Section>
  );
}

function PinItem({ pinned, onPin }: { pinned: boolean; onPin: (pinned: boolean) => void }) {
  return (
    <Menu.Item icon={icons.moveUp} onClick={() => onPin(!pinned)}>
      {pinned ? t("shell.unpin", "Unpin") : t("shell.pin", "Pin to the top")}
    </Menu.Item>
  );
}

const CopyLinkItem = ({ href }: { href: string }) => (
  <Menu.Item icon={icons.copy} onClick={() => copyLink(new URL(href, document.baseURI).href)}>
    {t("shell.copyLink", "Copy link")}
  </Menu.Item>
);

export function ProjectMenu({ org, project, pinned }: { org: string; project: string; pinned: boolean }) {
  const user = useSession().user.id;
  // Seen as somebody else, a pin would be one's own, or land with that person's name on one's own device.
  const viewAs = useViewAs();
  return (
    <>
      {!viewAs && <PinItem pinned={pinned} onPin={(next) => pinProject(user, project, next)} />}
      <CopyLinkItem href={projectPath(org, project)} />
    </>
  );
}

interface Creation {
  label: string;
  icon: IconData;
  href: string;
  allowed: boolean;
}

/** The + beside a heading. One thing to create: it goes straight there, with its name; more: a menu of them; none: no +. */
function CreateButton({ label, all }: { label: string; all: Creation[] }) {
  const create = useCreateAction();
  const navigate = useNavigate();
  const own = all.filter((c) => c.allowed);
  const pathname = useLocation({ select: (l) => l.pathname });
  // On the page that already creates it, its own form opens; from anywhere else the page opens with it. The name alone
  // doesn't say so: the organization's limits are added under the same one.
  const go = (c: Creation) => (create?.label === c.label && c.href.split("?")[0] === pathname ? create.run() : void navigate({ href: c.href }));
  const [only] = own;
  if (!only) return null;
  if (own.length === 1) return <AppSidebarSectionAction icon={icons.add} label={only.label} onClick={() => go(only)} />;
  return (
    <AppSidebarSectionAction icon={icons.add} label={label}>
      {own.map((c) => (
        <Menu.Item key={c.href} icon={c.icon} onClick={() => go(c)}>
          {c.label}
        </Menu.Item>
      ))}
    </AppSidebarSectionAction>
  );
}

export function ProjectCreate({ org }: { org: string }) {
  const label = t("shell.create.project", "Create project");
  const allowed = useOrgRights(org).has("projects.create");
  return <CreateButton label={label} all={[{ label, icon: icons.project, href: `${orgPath(org)}/projects?create=true`, allowed }]} />;
}

export function GatewayCreate({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const base = projectPath(org, project);
  const may = (view: string, ...one: string[]) => rights.has(view) && one.some((r) => rights.has(r));
  return (
    <CreateButton
      label={t("common.create", "Create")}
      all={[
        {
          label: t("shell.create.key", "Create key"),
          icon: icons.key,
          href: `${base}/keys?create=true`,
          allowed: may("keys.all.view", "keys.own.create", "keys.all.create"),
        },
        { label: t("shell.create.models", "Add models"), icon: icons.model, href: `${base}/models?add=true`, allowed: may("models.view", "models.manage") },
        { label: t("shell.create.alias", "Create alias"), icon: icons.alias, href: `${base}/models/aliases/new`, allowed: may("models.view", "models.manage") },
        { label: t("shell.create.prompt", "New prompt"), icon: icons.pdf, href: `${base}/prompts?add=true`, allowed: may("prompts.view", "prompts.manage") },
        { label: t("shell.create.source", "Add source"), icon: icons.source, href: `${base}/sources?add=true`, allowed: may("sources.view", "sources.manage") },
        { label: t("shell.create.limit", "Add limit"), icon: icons.limit, href: `${base}/limits?add=true`, allowed: may("limits.view", "limits.manage") },
      ]}
    />
  );
}

const sameElsewhere = (org: string, project: string, next: string) =>
  placeOf(window.location.pathname).project ? samePage(org, project, next, window.location) : projectPath(org, next);

/** Opens another project on the page people are on, or on its overview where they may not open that. */
export function useSwitchProject(org: string, project: string): (next: string) => Promise<void> {
  const navigate = useNavigate();
  const client = useQueryClient();
  const session = useSession();
  const choice = useRef(0);
  return async (next: string) => {
    const href = sameElsewhere(org, project, next);
    const mine = ++choice.current;
    const from = window.location.href;
    const right = PROJECT_PAGES.find((p) => p.path === href.split(/[/?]/)[5])?.right;
    // The page's gate waits for both; asked for together, the page comes one answer sooner.
    void client.prefetchQuery(projectQuery(org, next));
    const rights = await client.ensureQueryData(projectRightsQuery(session, org, next)).then(
      (a) => a.rights,
      () => undefined,
    );
    // While the rights were on their way the person went elsewhere, or chose another project.
    if (mine !== choice.current || window.location.href !== from) return;
    await navigate({ href: !right || !rights || rights.has(right) ? href : projectPath(org, next) });
  };
}

/** The project's name over its pages; it opens the list of the organization's projects, which loads only then. */
export function ProjectTitle({ org, project, name, action }: { org: string; project: string; name: string; action: ReactNode }) {
  const [open, setOpen] = useState(false);
  const projects = useQuery({ ...orgProjectsQuery(org), enabled: open }).data;
  const navigate = useNavigate();
  const recentProjects = useRecentProjects();
  // Last used first, then by name.
  const list = projects && byUse(projects, [], recentProjects);
  const go = useSwitchProject(org, project);
  return (
    <AppSidebar.Title
      action={action}
      picker={{
        label: t("shell.switchProject", "Switch project"),
        placeholder: t("shell.searchProjects", "Search projects"),
        options: list?.map((p) => ({ value: p.id, label: p.name, href: sameElsewhere(org, project, p.id), leading: <ProjectPicture org={org} project={p} /> })),
        value: project,
        onValueChange: (next) => void go(next),
        onOpenChange: setOpen,
        all: { label: t("shell.allProjects", "All projects"), onSelect: () => void navigate({ href: `${orgPath(org)}/projects` }) },
      }}
    >
      {name}
    </AppSidebar.Title>
  );
}
