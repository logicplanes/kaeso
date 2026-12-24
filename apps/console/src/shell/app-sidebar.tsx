import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useLocation } from "@tanstack/react-router";
import { Sidebar, icons } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { isApiError } from "~/api/errors";
import type { ProjectView } from "~/api/generated/types";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { useMemberships, useOrgRights } from "~/auth/session";
import { compareNames } from "~/format/collate";
import { t } from "~/i18n";
import { readStored, writeStored } from "~/storage";
import { PROJECT_ROWS_KEY, readLast, readRecentProjects } from "./last";
import { openPalette } from "./palette-store";
import { AccountSwitcher, OrgSwitcher } from "./org-switcher";
import { ORG_ADMINISTRATION_PAGES, ORG_AREA_PAGES, PROJECT_GROUPS, orgPath, placePath, projectPath } from "./pages";
import { ProjectPicture } from "~/kaeso/project-picture";
import { useProjectPages } from "./project-pages";
import { readRecent, type RecentIcons } from "./recent";
import { useViewAs } from "~/auth/view-as";
import { useShellParams } from "./params";
import { useSidebarMenus } from "./sidebar-menus-load";

const RECENT_ICON: RecentIcons = {
  key: icons.key,
  model: icons.model,
  member: icons.member,
  "service-account": icons.serviceAccount,
  request: icons.requestLog,
};

function useShellOrg(): string | undefined {
  const params = useShellParams();
  const memberships = useMemberships();
  return params.org ?? readLast()?.org ?? memberships[0]?.org_id;
}

export function BackToApp({ org }: { org: string | undefined }) {
  const last = readLast();
  return <Sidebar.BackLink href={last ? placePath(last) : org ? orgPath(org) : "/"}>{t("shell.backToApp", "Back to app")}</Sidebar.BackLink>;
}

export function PlaceLead({ settings }: { settings: boolean }) {
  const org = useShellOrg();
  const menus = useSidebarMenus();
  if (settings) return <BackToApp org={org} />;
  if (!org) return null;
  return (
    <>
      <OrgSwitcher org={org} />
      {menus && <menus.PhoneProject />}
    </>
  );
}

export function AppSidebar() {
  const params = useShellParams();
  const org = useShellOrg();
  const project = params.project;
  const opened = useQuery({ ...projectQuery(org ?? "", project ?? ""), enabled: !!org && !!project });
  const gone = isApiError(opened.error) && (opened.error.type === "not_found" || opened.error.type === "permission_denied");
  return (
    <Sidebar aria-label={t("shell.sidebar", "Console")}>
      <Sidebar.Brand lead={org ? <OrgSwitcher org={org} /> : undefined} wordmark={false}>
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Search label={t("common.search", "Search")} shortcut={["mod", "k"]} onClick={openPalette} />
      <Sidebar.Content>{org && project && !gone ? <ProjectArea org={org} project={project} /> : org && <OrgArea org={org} />}</Sidebar.Content>
      <Sidebar.Footer>
        <AccountSwitcher />
      </Sidebar.Footer>
    </Sidebar>
  );
}

function OrgArea({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const pathname = useLocation({ select: (l) => l.pathname });
  const base = orgPath(org);
  return (
    <>
      <Sidebar.Group>
        {ORG_AREA_PAGES.filter((p) => rights.has(p.right)).map((p) => {
          const href = p.path ? `${base}/${p.path}` : base;
          return (
            <Sidebar.Item
              key={p.id}
              icon={p.icon}
              href={href}
              active={pathname === href || pathname === `${href}/` || (!!p.subpages && pathname.startsWith(`${href}/`))}
            >
              {p.label()}
            </Sidebar.Item>
          );
        })}
      </Sidebar.Group>
      <Projects key={org} org={org} />
      <OrgAdministration org={org} />
      <Recent org={org} />
    </>
  );
}

function OrgAdministration({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const pages = ORG_ADMINISTRATION_PAGES.filter((p) => rights.has(p.right));
  if (!pages.length) return null;
  return (
    <Sidebar.Group label={t("shell.group.administration", "Administration")} collapsible={false}>
      {pages.map((p) => (
        <Sidebar.Item key={p.id} icon={p.icon} href={`/settings/orgs/${org}/${p.path}`}>
          {p.label()}
        </Sidebar.Item>
      ))}
    </Sidebar.Group>
  );
}

function ProjectArea({ org, project }: { org: string; project: string }) {
  const pages = useProjectPages(org, project);
  const pathname = useLocation({ select: (l) => l.pathname });
  const base = projectPath(org, project);
  const groups = PROJECT_GROUPS.map((group) => ({ group, own: pages.filter((p) => p.group === group.id) })).filter(({ own }) => own.length > 0);
  const list = (own: typeof pages) =>
    own.map((p) => {
      const href = p.path ? `${base}/${p.path}` : base;
      const active = p.path ? pathname === href || pathname.startsWith(`${href}/`) : pathname === base;
      return (
        <Sidebar.Item key={p.id} icon={p.icon} href={href} active={active} shortcut={[["g"], [p.key]]}>
          {p.label()}
        </Sidebar.Item>
      );
    });
  const [first, ...rest] = groups;
  const name = useQuery(projectQuery(org, project)).data?.name;
  const lead = first && !first.group.label ? first : undefined;
  return (
    <>
      <Sidebar.Group>
        <Sidebar.Item icon={icons.chevronLeft} href={`${orgPath(org)}/projects`}>
          {t("shell.allProjects", "All projects")}
        </Sidebar.Item>
      </Sidebar.Group>
      {lead && (
        <Sidebar.Group label={name} collapsible={false}>
          {list(lead.own)}
        </Sidebar.Group>
      )}
      {(lead ? rest : groups).map(({ group, own }) => (
        <Sidebar.Group key={group.id} label={group.label?.()} collapsible={false}>
          {list(own)}
        </Sidebar.Group>
      ))}
    </>
  );
}

// More projects than fit beside the pages: the ones opened last and a way to all of them, so Administration stays in the window.
const PROJECTS_AT_MOST = 20;
const PROJECTS_SHOWN = 5;

function recentFirst(projects: ProjectView[], recent: string[]): ProjectView[] {
  const place = (p: ProjectView) => (recent.includes(p.id) ? recent.indexOf(p.id) : recent.length);
  return [...projects].sort((a, b) => place(a) - place(b) || compareNames(a.name, b.name));
}

function lastProjectRows(): number {
  const rows = Number(readStored(PROJECT_ROWS_KEY) ?? Number.NaN);
  return Number.isInteger(rows) && rows >= 0 && rows <= PROJECTS_AT_MOST ? rows : 2;
}

function Projects({ org }: { org: string }) {
  const projects = useQuery(orgProjectsQuery(org));
  const viewAs = useViewAs();
  const all = projects.data ?? [];
  const list = all.length > PROJECTS_AT_MOST ? recentFirst(all, viewAs ? [] : readRecentProjects()).slice(0, PROJECTS_SHOWN) : all;
  const rows = list.length + (list.length < all.length ? 1 : 0);
  // The rows there were last time are held while the projects load, or what stands under them jumps.
  const [known] = useState(lastProjectRows);
  const own = projects.isSuccess && !viewAs;
  useEffect(() => {
    if (own) writeStored(PROJECT_ROWS_KEY, String(rows));
  }, [own, rows]);
  return (
    <Sidebar.Group label={t("common.projects", "Projects")} id="projects">
      {projects.isPending && <Sidebar.Loading rows={known} />}
      {list.map((p) => (
        <Sidebar.Item key={p.id} leading={<ProjectPicture org={org} project={p} />} href={projectPath(org, p.id)}>
          {p.name}
        </Sidebar.Item>
      ))}
      {list.length < all.length && (
        <Sidebar.Item icon={icons.project} href={`${orgPath(org)}/projects`}>
          {t("shell.allProjectsCount", "All {count} projects", { count: formatNumber(all.length) })}
        </Sidebar.Item>
      )}
    </Sidebar.Group>
  );
}

function Recent({ org }: { org: string }) {
  const base = `${orgPath(org)}/`;
  const recent = readRecent().filter((r) => r.href.startsWith(base));
  if (useViewAs() || !recent.length) return null;
  return (
    <Sidebar.Group label={t("shell.palette.recent", "Recent")} id="recent">
      {recent.map((r) => (
        <Sidebar.Item key={`${r.kind}:${r.id}`} icon={RECENT_ICON[r.kind]} href={r.href}>
          {r.label}
        </Sidebar.Item>
      ))}
    </Sidebar.Group>
  );
}
