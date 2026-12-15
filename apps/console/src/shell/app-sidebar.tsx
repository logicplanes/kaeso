import { Suspense, lazy, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useLocation, useParams } from "@tanstack/react-router";
import { AppSidebar, icons } from "@logicplanes/kaeso-ui";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { useMemberships, useOrgRights, useProjectMember, useSession } from "~/auth/session";
import { useProjectRights } from "~/auth/rights";
import { t } from "~/i18n";
import { docsPage } from "~/format/docs";
import { readLast } from "./last";
import { openPalette } from "./palette-store";
import { AccountSwitcher, OrgSwitcher } from "./org-switcher";
import { ORG_AREA_PAGES, PROJECT_FIRST, orgPath, placePath, projectPath, type ProjectPage } from "./pages";
import { ORG_SETTINGS_PAGES, type SettingsPage } from "./org-settings-pages";
import { ProjectPicture } from "~/kaeso/project-picture";
import { useProjectPages } from "./project-pages";
import { readRecent, type RecentIcons } from "./recent";
import { useViewAs } from "~/auth/view-as";
import { useCreateAction } from "./create-action";
import { OpensWhenReady, useSidebarMenus } from "./sidebar-menus-load";
import { openCreateOrg } from "./create-org-host";
import type { NewEntry } from "./sidebar-menus";

const RECENT_ICON: RecentIcons = {
  key: icons.key,
  model: icons.model,
  member: icons.member,
  "service-account": icons.serviceAccount,
  request: icons.requestLog,
};

// The tree lists this many recent items, so its first view fits a laptop's window; the palette keeps the longer list.
const RECENT = 3;

// The organization's settings wait under More after Providers and MCP servers, these first: they open the settings area,
// where they live, and leave the tree's height to the projects.
const ORG_MORE_FIRST = ["members", "limits", "audit-log", "general"] as const;

// The budget ring reads limits and formats money, which no first page needs; it comes in after them.
const SpendMeter = lazy(() => import("./spend-meter").then((m) => ({ default: m.SpendMeter })));

const here = (pathname: string, href: string) => pathname === href || pathname.startsWith(`${href}/`);

/** The console's navigation: the rail of areas, and beside it the panel of the area shown, the tree or the settings. */
export function ConsoleSidebar({ settings }: { settings?: ReactNode | undefined }) {
  const params = useParams({ strict: false });
  const memberships = useMemberships();
  const last = readLast();
  const org = params.org ?? last?.org ?? memberships[0]?.org_id;
  return (
    <AppSidebar aria-label={settings ? t("common.settings", "Settings") : t("shell.sidebar", "Console")} rail={<ConsoleRail org={org} settings={!!settings} />}>
      {settings ?? (org ? <HomePanel org={org} /> : <AppSidebar.Title>{t("shell.rail.home", "Home")}</AppSidebar.Title>)}
    </AppSidebar>
  );
}

function ConsoleRail({ org, settings }: { org: string | undefined; settings: boolean }) {
  const params = useParams({ strict: false });
  const orgRights = useOrgRights(org ?? "");
  const last = readLast();
  const home = last ? placePath(last) : org ? orgPath(org) : "/";
  const orgSettings = org ? ORG_SETTINGS_PAGES.find((p) => !p.right || orgRights.has(p.right)) : undefined;
  const settingsHome = org && orgSettings ? `/settings/orgs/${org}/${orgSettings.path}` : "/settings/account/profile";
  return (
    <AppSidebar.Rail
      aria-label={t("shell.rail.areas", "Areas")}
      head={org && <OrgSwitcher org={org} />}
      foot={
        <>
          <AppSidebar.RailItem icon={icons.documentation} label={t("shell.documentation", "Documentation")} href={docsPage("/")} external />
          {org && (
            <Suspense fallback={null}>
              <SpendMeter org={org} {...(params.project ? { project: params.project } : {})} />
            </Suspense>
          )}
          <AccountSwitcher {...(org ? { org } : {})} />
        </>
      }
    >
      <AppSidebar.RailItem icon={icons.home} label={t("shell.rail.home", "Home")} href={home} active={!settings} />
      <AppSidebar.RailItem icon={icons.search} label={t("common.search", "Search")} shortcut={["mod", "k"]} onClick={openPalette} />
      <AppSidebar.RailItem icon={icons.settings} label={t("common.settings", "Settings")} href={settingsHome} active={settings} />
    </AppSidebar.Rail>
  );
}

function HomePanel({ org }: { org: string }) {
  const session = useSession();
  const name = session.memberships.find((m) => m.org_id === org)?.org_name ?? t("common.organization", "Organization");
  return (
    <>
      <AppSidebar.Title
        actions={
          <>
            <OrgActions org={org} />
            <NewButton org={org} />
          </>
        }
      >
        {name}
      </AppSidebar.Title>
      <AppSidebar.Content>
        <TopRows org={org} />
        <Recent org={org} />
        <Organization org={org} />
        <Projects org={org} />
      </AppSidebar.Content>
    </>
  );
}

function OrgActions({ org }: { org: string }) {
  const menus = useSidebarMenus();
  return (
    <OpensWhenReady ready={!!menus}>
      <AppSidebar.TitleButton icon={icons.more} label={t("shell.orgActions", "Organization actions")}>
        {menus && <menus.OrgActionsMenu org={org} />}
      </AppSidebar.TitleButton>
    </OpensWhenReady>
  );
}

/** What the person may create from here: the page's own action first, then the flows the console has, each only with its right. */
function useNewEntries(org: string): NewEntry[] {
  const session = useSession();
  const params = useParams({ strict: false });
  const pathname = useLocation({ select: (l) => l.pathname });
  const orgRights = useOrgRights(org);
  const page = useCreateAction();
  const project = params.project ?? (readLast()?.org === org ? readLast()?.project : undefined);
  const projectRights = useProjectRights(org, project ?? "");
  const projectName = useQuery({ ...orgProjectsQuery(org), select: (list) => list.find((p) => p.id === project)?.name }).data;
  const entries: NewEntry[] = [];
  if (page)
    entries.push({ id: "page", label: page.label, run: page.run, shortcut: ["c"], ...(page.disabledReason ? { disabledReason: page.disabledReason } : {}) });
  // The page that offers a flow itself has it first already, as its own action.
  const offer = (entry: NewEntry & { href: string }) => {
    const page = entry.href.split("?")[0];
    if (pathname !== page && pathname !== `${page}/`) entries.push(entry);
  };
  if (project && projectName) {
    const base = projectPath(org, project);
    if (projectRights.has("keys.own.create") || projectRights.has("keys.all.create"))
      offer({ id: "key", group: projectName, label: t("shell.new.key", "Create key"), href: `${base}/keys?create=true` });
    if (projectRights.has("service_accounts.create"))
      offer({
        id: "service-account",
        group: projectName,
        label: t("shell.new.serviceAccount", "Create service account"),
        href: `${base}/service-accounts?create=true`,
      });
  }
  const orgName = session.memberships.find((m) => m.org_id === org)?.org_name;
  if (orgRights.has("projects.create"))
    offer({ id: "project", group: orgName, label: t("shell.new.project", "Create project"), href: `${orgPath(org)}/projects?create=true` });
  if (orgRights.has("members.invite"))
    offer({ id: "invite", group: orgName, label: t("shell.new.invite", "Invite members"), href: `/settings/orgs/${org}/members?invite=true` });
  if (session.can_create_orgs) entries.push({ id: "org", label: t("shell.createOrg", "Create organization"), run: openCreateOrg });
  return entries;
}

function NewButton({ org }: { org: string }) {
  const menus = useSidebarMenus();
  const entries = useNewEntries(org);
  if (!entries.length) return null;
  return (
    <OpensWhenReady ready={!!menus}>
      <AppSidebar.TitleButton icon={icons.add} label={t("shell.new", "New")} filled>
        {menus && <menus.NewMenu entries={entries} />}
      </AppSidebar.TitleButton>
    </OpensWhenReady>
  );
}

function TopRows({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const pathname = useLocation({ select: (l) => l.pathname });
  const base = orgPath(org);
  const top = ORG_AREA_PAGES.filter((p) => (p.id === "overview" || p.id === "analytics") && rights.has(p.right));
  if (!top.length) return null;
  return (
    <AppSidebar.Group>
      {top.map((p) => {
        const href = p.path ? `${base}/${p.path}` : base;
        return (
          <AppSidebar.Item key={p.id} icon={p.icon} href={href} active={p.subpages ? here(pathname, href) : pathname === href || pathname === `${href}/`}>
            {p.label()}
          </AppSidebar.Item>
        );
      })}
    </AppSidebar.Group>
  );
}

function Recent({ org }: { org: string }) {
  const base = `${orgPath(org)}/`;
  const recent = readRecent()
    .filter((r) => r.href.startsWith(base))
    .slice(0, RECENT);
  if (useViewAs() || !recent.length) return null;
  return (
    <AppSidebar.Group label={t("shell.palette.recent", "Recent")} id="recent">
      {recent.map((r) => (
        <AppSidebar.Item key={`${r.kind}:${r.id}`} icon={RECENT_ICON[r.kind]} href={r.href}>
          {r.label}
        </AppSidebar.Item>
      ))}
    </AppSidebar.Group>
  );
}

function Organization({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const pathname = useLocation({ select: (l) => l.pathname });
  const allowed = (p: { right?: string | undefined }) => !p.right || rights.has(p.right);
  const area = ORG_AREA_PAGES.filter((p) => (p.id === "providers" || p.id === "mcp-servers") && allowed(p)).map((p) => ({
    id: p.id,
    label: p.label(),
    icon: p.icon,
    href: `${orgPath(org)}/${p.path}`,
  }));
  const setting = (p: SettingsPage) => ({
    id: p.id,
    label: p.id === "general" ? t("common.settings", "Settings") : p.label(),
    icon: p.icon,
    href: `/settings/orgs/${org}/${p.path}`,
  });
  const pages = ORG_SETTINGS_PAGES.filter(allowed);
  const listed = area;
  const rank = (id: string) => ((ORG_MORE_FIRST as readonly string[]).includes(id) ? (ORG_MORE_FIRST as readonly string[]).indexOf(id) : ORG_MORE_FIRST.length);
  const more = [...pages].sort((a, b) => rank(a.id) - rank(b.id)).map(setting);
  if (!listed.length && !more.length) return null;
  const row = (p: { id: string; label: string; icon: (typeof icons)[keyof typeof icons]; href: string }) => (
    <AppSidebar.Item key={p.id} icon={p.icon} href={p.href} active={here(pathname, p.href)}>
      {p.label}
    </AppSidebar.Item>
  );
  return (
    <AppSidebar.Group label={t("common.organization", "Organization")} id="organization">
      {listed.map(row)}
      {more.length > 0 && (
        <AppSidebar.Branch id="organization:more" icon={icons.more} label={t("shell.more", "More")} flat current={more.some((p) => here(pathname, p.href))}>
          {more.map(row)}
        </AppSidebar.Branch>
      )}
    </AppSidebar.Group>
  );
}

function Projects({ org }: { org: string }) {
  const projects = useQuery(orgProjectsQuery(org));
  const pathname = useLocation({ select: (l) => l.pathname });
  const params = useParams({ strict: false });
  const page = `${orgPath(org)}/projects`;
  // The project the page is in stands in the tree even when the organization's list leaves it out.
  const inside = params.org === org ? params.project : undefined;
  const missing = !!inside && !!projects.data && !projects.data.some((p) => p.id === inside);
  const opened = useQuery({ ...projectQuery(org, inside ?? ""), enabled: missing });
  const list = [...(missing && opened.data ? [opened.data] : []), ...(projects.data ?? [])];
  return (
    <AppSidebar.Group label={t("common.projects", "Projects")} id="projects">
      {projects.isPending && <AppSidebar.Loading rows={2} />}
      {list.map((p) => (
        <AppSidebar.Branch
          key={p.id}
          id={`project:${p.id}`}
          label={p.name}
          leading={<ProjectPicture org={org} project={p} />}
          current={here(pathname, projectPath(org, p.id))}
        >
          <ProjectPages org={org} project={p.id} />
        </AppSidebar.Branch>
      ))}
      <AppSidebar.Item quiet href={page} active={pathname === page || pathname === `${page}/`}>
        {t("shell.allProjects", "All projects")}
      </AppSidebar.Item>
    </AppSidebar.Group>
  );
}

function ProjectPages({ org, project }: { org: string; project: string }) {
  const pages = useProjectPages(org, project);
  const known = useProjectMember(org, project) !== undefined;
  const pathname = useLocation({ select: (l) => l.pathname });
  const base = projectPath(org, project);
  if (!known) return <AppSidebar.Loading rows={3} />;
  const href = (p: ProjectPage) => (p.path ? `${base}/${p.path}` : base);
  const active = (p: ProjectPage) => (p.path ? here(pathname, href(p)) : pathname === base || pathname === `${base}/`);
  const item = (p: ProjectPage) => (
    <AppSidebar.Item key={p.id} icon={p.icon} href={href(p)} active={active(p)} shortcut={[["g"], [p.key]]}>
      {p.label()}
    </AppSidebar.Item>
  );
  const first = PROJECT_FIRST.flatMap((id) => pages.filter((p) => p.id === id));
  const more = pages.filter((p) => !(PROJECT_FIRST as readonly string[]).includes(p.id));
  return (
    <>
      {first.map(item)}
      {more.length > 0 && (
        <AppSidebar.Branch id={`project:${project}:more`} icon={icons.more} label={t("shell.more", "More")} flat current={more.some(active)}>
          {more.map(item)}
        </AppSidebar.Branch>
      )}
    </>
  );
}
