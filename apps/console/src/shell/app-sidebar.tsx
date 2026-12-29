import { useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useLocation, useNavigate } from "@tanstack/react-router";
import { AppSidebar, type AppSidebarProps, PhoneNavPending, icons, useInNavigationSheet, useNavigationSheet } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { isApiError } from "~/api/errors";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { projectRightsQuery, useMemberships, useOrgRights, useSession } from "~/auth/session";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { ProjectPicture } from "~/kaeso/project-picture";
import { areaKeys, placeOf } from "./areas";
import { lastProject, readLast } from "./last";
import { openPalette } from "./palette-store";
import { AccountSwitcher, OrgSwitcher } from "./org-switcher";
import { ORG_AREA_PAGES, PROJECT_GROUPS, orgPath, projectPath } from "./pages";
import { usePinnedProjects } from "./pins";
import { PROJECTS_AT_MOST, lastProjectRows, shownProjects, useKeptProjectRows, useRecentProjects } from "./project-list";
import { useProjectPages } from "./project-pages";
import { usePageOnScreen, useShown } from "./shown-place";
import { useSidebarMenus, useSidebarMenusAgain } from "./sidebar-menus-load";

function useShellOrg(): string | undefined {
  const { org } = placeOf(useShown().pathname);
  const memberships = useMemberships();
  return org ?? readLast()?.org ?? memberships[0]?.org_id;
}

/** What needs the person, in words, by the page that shows it; `shell/marks.tsx` fills it once the page is idle. */
export type MarkedPages = Partial<Record<"limits" | "keys" | "providers" | "updates", string>>;

/** The page each area was left on, where that is another than its first; `shell/left-pages.ts` fills it. */
export interface LeftPages {
  home?: string;
  project?: string;
  settings?: string;
}

/** Apart, so that a page that arrives draws only the column anew, not what stands in it. */
const Sidebar = (props: AppSidebarProps) => <AppSidebar {...props} page={usePageOnScreen()} />;

/** The console's navigation: the rail of its areas and the panel of the one the page is in. */
export function ConsoleSidebar({ settings }: { settings: ReactNode }) {
  const { pathname } = useShown();
  const org = useShellOrg();
  const inSheet = useInNavigationSheet();
  // Couldn't they be loaded, a phone's menu tries again each time it is opened.
  const { menus, failed } = useSidebarMenusAgain(useNavigationSheet().open);
  const place = placeOf(pathname);
  const [marks, setMarks] = useState<MarkedPages>({});
  const [left, setLeft] = useState<LeftPages>({});
  const opened = useQuery({ ...projectQuery(org ?? "", place.project ?? ""), enabled: !!org && !!place.project });
  const gone = isApiError(opened.error) && (opened.error.type === "not_found" || opened.error.type === "permission_denied");
  const area = gone ? "home" : place.area;
  // Only what the console has already read: the rail never asks for the list itself.
  const listed = useQuery({ ...orgProjectsQuery(org ?? ""), enabled: false }).data;
  const remembered = gone ? undefined : (place.project ?? lastProject(org));
  const known = place.project || !listed || listed.some((p) => p.id === remembered) ? remembered : undefined;
  const project = known ?? listed?.[0]?.id;
  if (inSheet)
    return menus ? (
      <>
        <menus.PhoneMenu org={org} project={project} area={area} marks={marks} />
        <menus.Beside org={org} pathname={pathname} project={project} marked={project} onMarks={setMarks} onLeft={setLeft} />
      </>
    ) : (
      <PhoneNavPending aria-label={t("shell.sidebar", "Console")}>
        {failed && t("shell.menu.failed", "The menu couldn't be loaded. Check your connection, then open it again.")}
      </PhoneNavPending>
    );
  return (
    <>
      <Sidebar
        aria-label={pathname.startsWith("/settings") ? t("common.settings", "Settings") : t("shell.sidebar", "Console")}
        area={area}
        rail={<Rail org={org} project={project} update={marks.updates} left={left} none={listed?.length === 0} />}
        panel={(shown) =>
          shown === "settings" ? (
            settings
          ) : !org ? (
            <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{""}</AppSidebar.Title>
          ) : shown === "project" && project ? (
            <ProjectPanel org={org} project={project} listed={listed?.find((p) => p.id === project)?.name} marks={marks} />
          ) : (
            <HomePanel org={org} marks={marks} />
          )
        }
      />
      {menus && (
        <menus.Beside org={org} pathname={pathname} project={project} marked={area === "project" ? project : undefined} onMarks={setMarks} onLeft={setLeft} />
      )}
    </>
  );
}

interface RailProps {
  /** There is no project to open yet, as far as the console knows. */
  none: boolean;
  org: string | undefined;
  project: string | undefined;
  update: string | undefined;
  left: LeftPages;
}

function Rail({ none, org, project, update, left }: RailProps) {
  return (
    <AppSidebar.Rail
      head={
        <>
          {org && <OrgSwitcher org={org} />}
          <AppSidebar.RailItem icon={icons.search} label={t("common.search", "Search")} shortcut={["mod", "k"]} onClick={openPalette} />
        </>
      }
      foot={
        <>
          <AppSidebar.RailItem icon={icons.help} label={t("account.about.docs", "Documentation")} href={docsPage("/")} external />
          <AccountSwitcher org={org} />
        </>
      }
    >
      <Areas org={org} project={project} update={update} left={left} none={none} />
    </AppSidebar.Rail>
  );
}

const areaKey = (n: string) => (areaKeys() ? { shortcut: ["alt", n] } : {});

function Areas({ org = "", project, update, left, none }: RailProps) {
  const rights = useOrgRights(org);
  return (
    <>
      {org && (
        <>
          <AppSidebar.RailItem area="home" icon={icons.home} label={t("shell.area.home", "Home")} href={left.home ?? orgPath(org)} {...areaKey("1")} />
          {/* Without a project it makes the first one, and is left out for people who may not. */}
          {(!none || rights.has("projects.create")) && (
            <AppSidebar.RailItem
              area="project"
              icon={icons.project}
              label={t("common.project", "Project")}
              href={left.project ?? (project ? projectPath(org, project) : `${orgPath(org)}/projects${none ? "?create=true" : ""}`)}
              {...areaKey("2")}
            />
          )}
        </>
      )}
      <AppSidebar.RailItem
        area="settings"
        icon={icons.settings}
        label={t("common.settings", "Settings")}
        mark={update}
        href={left.settings ?? "/settings/account/profile"}
        {...areaKey("3")}
      />
    </>
  );
}

function Projects({ org }: { org: string }) {
  const session = useSession();
  const rights = useOrgRights(org);
  const pathname = useLocation({ select: (l) => l.pathname });
  const menus = useSidebarMenus();
  const projects = useQuery(orgProjectsQuery(org));
  const pinned = usePinnedProjects(session.user.id);
  const all = projects.data ?? [];
  const list = shownProjects(all, pinned, useRecentProjects(), PROJECTS_AT_MOST);
  // The rows there were last time are held while the projects load, or what stands under them jumps.
  const [known] = useState(lastProjectRows);
  useKeptProjectRows(projects.isSuccess ? list.length : undefined);
  if (!rights.has("org.view") && !all.length) return null;
  const href = `${orgPath(org)}/projects`;
  return (
    <AppSidebar.Section label={t("common.projects", "Projects")} id="projects" action={menus && <menus.ProjectCreate org={org} />}>
      {projects.isPending && <AppSidebar.Loading rows={known} />}
      {list.map((p) => (
        <AppSidebar.Item
          key={p.id}
          leading={<ProjectPicture org={org} project={p} />}
          href={projectPath(org, p.id)}
          menu={menus && <menus.ProjectMenu org={org} project={p.id} pinned={pinned.includes(p.id)} />}
        >
          {p.name}
        </AppSidebar.Item>
      ))}
      {rights.has("org.view") && (
        <AppSidebar.Item quiet href={href} active={pathname === href}>
          {list.length < all.length
            ? t("shell.allProjectsCount", "All {count} projects", { count: formatNumber(all.length) })
            : t("shell.allProjects", "All projects")}
        </AppSidebar.Item>
      )}
    </AppSidebar.Section>
  );
}

function HomePanel({ org, marks }: { org: string; marks: MarkedPages }) {
  const session = useSession();
  const rights = useOrgRights(org);
  const pathname = useLocation({ select: (l) => l.pathname });
  const menus = useSidebarMenus();
  const base = orgPath(org);
  const name = session.memberships.find((m) => m.org_id === org)?.org_name ?? t("common.organization", "Organization");
  return (
    <>
      <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{name}</AppSidebar.Title>
      <AppSidebar.Content>
        <AppSidebar.Section>
          {ORG_AREA_PAGES.filter((p) => p.id !== "projects" && rights.has(p.right)).map((p) => {
            const href = p.path ? `${base}/${p.path}` : base;
            return (
              <AppSidebar.Item
                key={p.id}
                icon={p.icon}
                href={href}
                active={pathname === href || pathname === `${href}/` || (!!p.subpages && pathname.startsWith(`${href}/`))}
                mark={p.id === "providers" ? marks.providers : undefined}
              >
                {p.label()}
              </AppSidebar.Item>
            );
          })}
        </AppSidebar.Section>
        <Projects key={org} org={org} />
        {menus && <menus.Recent org={org} />}
      </AppSidebar.Content>
    </>
  );
}

/** The project's name over its pages; it opens the list of the organization's projects, which loads only then. */
function ProjectTitle({ org, project, name }: { org: string; project: string; name: string | undefined }) {
  const [open, setOpen] = useState(false);
  const projects = useQuery({ ...orgProjectsQuery(org), enabled: open }).data;
  const navigate = useNavigate();
  const recentProjects = useRecentProjects();
  // Last used first, then by name, as it was when the list opened: a chosen project is the last used one at once, and would
  // jump to the top while the list still fades.
  const [asOpened, setAsOpened] = useState(recentProjects);
  const menus = useSidebarMenus();
  const onOpenChange = (next: boolean) => {
    if (next) setAsOpened(recentProjects);
    setOpen(next);
  };
  const go = (href: string) => void navigate({ href });
  // One title before and after the list's code is there: another would take the button beside the name from under a pointer or the focus.
  return (
    <AppSidebar.Title
      action={<AppSidebar.CollapseToggle />}
      picker={menus?.projectPicker({ org, project, projects, recentProjects: asOpened, onOpenChange, go })}
    >
      {name}
    </AppSidebar.Title>
  );
}

function ProjectPanel({ org, project, listed, marks }: { org: string; project: string; listed: string | undefined; marks: MarkedPages }) {
  const session = useSession();
  const pages = useProjectPages(org, project);
  const waits = useQuery(projectRightsQuery(session, org, project)).isPending;
  const known = useQuery(projectQuery(org, project));
  const name = known.data?.name ?? listed ?? (known.isError ? t("common.project", "Project") : undefined);
  const pathname = useLocation({ select: (l) => l.pathname });
  const menus = useSidebarMenus();
  const base = projectPath(org, project);
  return (
    <>
      <ProjectTitle org={org} project={project} name={name} />
      <AppSidebar.Content>
        {waits && (
          <AppSidebar.Section>
            <AppSidebar.Loading rows={5} />
          </AppSidebar.Section>
        )}
        {PROJECT_GROUPS.map((group) => {
          const own = pages.filter((p) => p.group === group.id);
          if (!own.length) return null;
          return (
            <AppSidebar.Section
              key={group.id}
              label={group.label?.()}
              action={group.id === "gateway" && menus && <menus.GatewayCreate org={org} project={project} />}
            >
              {own.map((p) => {
                const href = p.path ? `${base}/${p.path}` : base;
                return (
                  <AppSidebar.Item
                    key={p.id}
                    icon={p.icon}
                    // The limits page then starts with the ones that are nearly used up.
                    href={p.id === "limits" && marks.limits ? `${href}?sort=used` : href}
                    active={pathname === href || (!!p.path && pathname.startsWith(`${href}/`))}
                    mark={p.id === "limits" ? marks.limits : p.id === "keys" ? marks.keys : undefined}
                    shortcut={[["g"], [p.key]]}
                    {...(p.id === "settings" ? { name: t("shell.projectSettings", "Project settings") } : {})}
                  >
                    {p.label()}
                  </AppSidebar.Item>
                );
              })}
            </AppSidebar.Section>
          );
        })}
        {menus && <menus.Recent org={org} project={project} />}
      </AppSidebar.Content>
    </>
  );
}
