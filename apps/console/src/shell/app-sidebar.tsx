import { Suspense, lazy } from "react";
import { useQuery } from "@tanstack/react-query";
import { useLocation, useParams } from "@tanstack/react-router";
import { Sidebar, icons } from "@logicplanes/kaeso-ui";
import { isApiError } from "~/api/errors";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { useMemberships, useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { readLast } from "./last";
import { openPalette } from "./palette-store";
import { AccountSwitcher, OrgSwitcher } from "./org-switcher";
import { ORG_ADMINISTRATION_PAGES, ORG_AREA_PAGES, PROJECT_GROUPS, orgPath, projectPath, type OrgAreaPage, type ProjectPage } from "./pages";
import { ProjectPicture } from "~/kaeso/project-picture";
import { useProjectPages } from "./project-pages";
import { readRecent, type RecentIcons } from "./recent";
import { useViewAs } from "~/auth/view-as";

const RECENT_ICON: RecentIcons = {
  key: icons.key,
  model: icons.model,
  member: icons.member,
  "service-account": icons.serviceAccount,
  request: icons.requestLog,
};

// The budget row reads limits and formats money, which no first page needs; it comes in after them.
const SpendMeter = lazy(() => import("./spend-meter").then((m) => ({ default: m.SpendMeter })));

export function AppSidebar() {
  const params = useParams({ strict: false });
  const memberships = useMemberships();
  const last = readLast();
  const org = params.org ?? last?.org ?? memberships[0]?.org_id;
  const project = params.project;
  const opened = useQuery({ ...projectQuery(org ?? "", project ?? ""), enabled: !!org && !!project });
  const gone = isApiError(opened.error) && (opened.error.type === "not_found" || opened.error.type === "permission_denied");
  const inProject = !!org && !!project && !gone;
  return (
    <Sidebar aria-label={t("shell.sidebar", "Console")}>
      <Sidebar.Brand lead={org ? <OrgSwitcher org={org} /> : undefined}>
        <Sidebar.Action icon={icons.search} label={t("common.search", "Search")} shortcut={["mod", "k"]} onClick={openPalette} />
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Content>{inProject ? <ProjectArea org={org} project={project} /> : org && <OrgArea org={org} />}</Sidebar.Content>
      <Sidebar.Footer layout="stack">
        {org && (
          <Suspense fallback={null}>
            <SpendMeter org={org} {...(inProject ? { project } : {})} />
          </Suspense>
        )}
        <AccountSwitcher {...(org ? { org } : {})} />
      </Sidebar.Footer>
    </Sidebar>
  );
}

function OrgArea({ org }: { org: string }) {
  const rights = useOrgRights(org);
  const pathname = useLocation({ select: (l) => l.pathname });
  const projects = useQuery(orgProjectsQuery(org));
  const base = orgPath(org);
  const shown = ORG_AREA_PAGES.filter((p) => rights.has(p.right));
  const item = (p: OrgAreaPage) => {
    const href = p.path ? `${base}/${p.path}` : base;
    const count = p.id === "projects" ? projects.data?.length : undefined;
    return (
      <Sidebar.Item
        key={p.id}
        icon={p.icon}
        href={href}
        active={pathname === href || pathname === `${href}/` || (!!p.subpages && pathname.startsWith(`${href}/`))}
        {...(count !== undefined ? { count } : {})}
      >
        {p.label()}
      </Sidebar.Item>
    );
  };
  const primary = shown.filter((p) => p.primary);
  const rest = shown.filter((p) => !p.primary);
  return (
    <>
      {primary.length > 0 && <Sidebar.Primary>{primary.map(item)}</Sidebar.Primary>}
      {rest.length > 0 && <Sidebar.Group>{rest.map(item)}</Sidebar.Group>}
      <Projects org={org} />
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
  const opened = useQuery(projectQuery(org, project)).data;
  const item = (p: ProjectPage) => {
    const href = p.path ? `${base}/${p.path}` : base;
    const active = p.path ? pathname === href || pathname.startsWith(`${href}/`) : pathname === base;
    return (
      <Sidebar.Item key={p.id} icon={p.icon} href={href} active={active} shortcut={[["g"], [p.key]]}>
        {p.label()}
      </Sidebar.Item>
    );
  };
  const primary = pages.filter((p) => p.primary);
  const groups = PROJECT_GROUPS.map((group) => ({ group, own: pages.filter((p) => p.group === group.id && !p.primary) })).filter(({ own }) => own.length > 0);
  return (
    <>
      <div className="flex flex-col gap-2">
        <Sidebar.Group>
          <Sidebar.Item icon={icons.chevronLeft} href={`${orgPath(org)}/projects`}>
            {t("shell.allProjects", "All projects")}
          </Sidebar.Item>
        </Sidebar.Group>
        <Sidebar.Place avatar={<ProjectPicture org={org} project={opened} />} label={opened?.name ?? ""} />
      </div>
      {primary.length > 0 && <Sidebar.Primary>{primary.map(item)}</Sidebar.Primary>}
      {groups.map(({ group, own }) => (
        <Sidebar.Group key={group.id} label={group.label?.()} collapsible={false}>
          {own.map(item)}
        </Sidebar.Group>
      ))}
    </>
  );
}

function Projects({ org }: { org: string }) {
  const projects = useQuery(orgProjectsQuery(org));
  const list = projects.data ?? [];
  return (
    <Sidebar.Group label={t("common.projects", "Projects")} id="projects">
      {projects.isPending && <Sidebar.Loading rows={2} />}
      {list.map((p) => (
        <Sidebar.Item key={p.id} leading={<ProjectPicture org={org} project={p} />} href={projectPath(org, p.id)}>
          {p.name}
        </Sidebar.Item>
      ))}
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
