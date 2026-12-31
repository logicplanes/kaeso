import { useCallback, useEffect, useReducer, useRef, useState } from "react";
import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import { useLocation } from "@tanstack/react-router";
import { Avatar, Button, PhoneNav, icons, useNavigationSheet } from "@logicplanes/kaeso-ui";
import { formatNumber } from "@logicplanes/kaeso-ui/format";
import { lazyModule, preload } from "@logicplanes/kaeso-ui/utils";
import type { ProjectView } from "~/api/generated/types";
import { orgProjectsQuery, projectQuery } from "~/api/queries/projects";
import { orgRights, projectRightsQuery, useMemberships, useOrgRights, useSession } from "~/auth/session";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { ProjectPicture } from "~/kaeso/project-picture";
import type { MarkedPages } from "./app-sidebar";
import type { Area } from "./areas";
import { openCreateOrg } from "./create-org-host";
import { desktopShell, switchInstance } from "./desktop";
import type { Found, PhoneSearchProps } from "./phone-search";
import { PROJECTS_AT_MOST as ROWS_AT_MOST, lastProjectRows, shownProjects, useKeptProjectRows, useRecentProjects } from "./project-list";
import { anyLegalLink } from "./legal-links";
import { ORG_AREA_PAGES, PROJECT_GROUPS, orgPath, projectPath } from "./pages";
import { usePinnedProjects } from "./pins";
import { useProjectPages } from "./project-pages";
import { useLeaveAtOnce } from "./shown-place";
import { isUnder, settingsPath, useSettingsGroups, type SettingsGroup } from "./settings-groups";
import { ORG_SETTINGS_PAGES } from "./settings-pages";
import { openFeedback, RECENT_ICON, useShownRecent, useSignOut, useSwitchProject } from "./sidebar-menus";

export interface PhoneMenuProps {
  org: string | undefined;
  /** The project the person is in, or was in last. */
  project: string | undefined;
  area: Area;
  marks: MarkedPages;
}

// More projects than this would push everything else out of sight.
const PROJECTS_AT_MOST = 6;
const RECENT_SHOWN = 3;

const at = (pathname: string, href: string) => pathname === href || pathname === `${href}/`;

const phoneSearch = () => import("./late-windows").then((late) => late.phoneSearch());
// Any of its files may be the lost one, so another try asks for all of them, not for the one the browser named.
const search = lazyModule(phoneSearch, { reimport: phoneSearch });

// Its code comes with the first touch of the field; what can't be loaded says so here, not in place of the whole console.
function Search(props: PhoneSearchProps) {
  const [, settled] = useReducer((n: number) => n + 1, 0);
  const [failed, setFailed] = useState(false);
  const part = search.current();
  const asking = useRef(false);
  useEffect(() => {
    if (part) return;
    let live = true;
    const ask = (again: boolean) => {
      asking.current = true;
      search.load().then(
        () => live && settled(),
        () => {
          if (!live) return;
          if (again) return ask(false);
          asking.current = false;
          setFailed(true);
        },
      );
    };
    // Every further letter tries again, after an older try too that is still failing.
    ask(asking.current);
    return () => {
      live = false;
    };
  }, [part, props.query]);
  if (part) return <part.PhoneSearch {...props} />;
  return failed ? <PhoneNav.Note>{t("shell.menu.searchFailed", "The search couldn't be loaded. Check your connection, then type on.")}</PhoneNav.Note> : null;
}

/** The console's navigation on a phone: the place, a search, the pages of an area and the areas, over the whole screen. */
export function PhoneMenu({ org, project, area, marks }: PhoneMenuProps) {
  const session = useSession();
  const memberships = useMemberships();
  const [shown, setShown] = useState(area);
  // The other places, or from the settings only the other organizations, whose settings follow.
  const [elsewhere, setElsewhere] = useState<"places" | "settings">();
  const [query, setQuery] = useState("");
  const first = useRef<Found | undefined>(undefined);
  const [said, setSaid] = useState("");
  // Closed, it stands ready where the person is, so opening it has nothing left to build.
  const { open, close } = useNavigationSheet();
  const leave = useLeaveAtOnce(open);
  if (!open && (shown !== area || elsewhere || query)) {
    setShown(area);
    setElsewhere(undefined);
    setQuery("");
  }
  const recent = useShownRecent(org ?? "");
  // Built before it is asked for, it asks for nothing itself: some organizations have a thousand projects.
  const asked = useQuery({ ...orgProjectsQuery(org ?? ""), enabled: !!org && open });
  const listed = asked.data;
  const recentProjects = useRecentProjects();
  const pinned = usePinnedProjects(session.user.id);
  useKeptProjectRows(listed && shownProjects(listed, pinned, recentProjects, ROWS_AT_MOST).length);
  const own = useQuery({ ...projectQuery(org ?? "", project ?? ""), enabled: !!org && !!project && shown === "project" }).data;
  const current = listed?.find((p) => p.id === project) ?? own;
  const member = memberships.find((m) => m.org_id === org);
  const orgName = member?.org_name ?? t("common.organization", "Organization");
  // Outside every organization there is nothing but the settings.
  const inSettings = shown === "settings" || !org;
  const elsewhereToGo = recent.length > 0 || (listed?.length ?? lastProjectRows()) > 1 || memberships.length > 1 || session.can_create_orgs;
  // Whether the name leads elsewhere is settled before the menu opens: it never turns from a button into words under a finger.
  const [others, setOthers] = useState(elsewhereToGo);
  if (!open && others !== elsewhereToGo) setOthers(elsewhereToGo);
  // As in the rail, the area is there until the organization is known to have no project.
  const projectArea = !!org && (!!project || listed?.length !== 0);
  const show = (next: Area) => {
    setElsewhere(undefined);
    setQuery("");
    setShown(next);
  };
  const inProject = shown === "project" && !!org && !!project;
  const searching = query.trim().length > 0;
  const keep = useCallback((found: Found | undefined) => {
    first.current = found;
  }, []);
  const places = useCallback(() => {
    setQuery("");
    setElsewhere("places");
  }, []);
  return (
    <PhoneNav
      aria-label={t("shell.sidebar", "Console")}
      said={said}
      shows={searching ? "found" : elsewhere ? `elsewhere ${elsewhere}` : inSettings ? "settings" : shown}
      onClickCapture={(e) => {
        if ((e.target as HTMLElement).closest("a[href], [data-leaves-navigation]")) leave();
      }}
      place={
        inSettings ? (
          <PhoneNav.Place
            avatar={<Avatar name={session.user.name} {...(session.user.avatar_url ? { src: session.user.avatar_url } : {})} size={24} decorative />}
          >
            {session.user.name}
          </PhoneNav.Place>
        ) : (
          <PhoneNav.Place
            avatar={
              inProject ? (
                <ProjectPicture org={org} project={current} size={24} />
              ) : (
                <Avatar name={orgName} {...(member?.org_avatar_url ? { src: member.org_avatar_url } : {})} kind="org" size={24} decorative />
              )
            }
            {...(others
              ? {
                  open: !!elsewhere,
                  description: t("shell.menu.elsewhere", "Other projects and organizations"),
                  onClick: () => {
                    setQuery("");
                    setElsewhere((o) => (o ? undefined : "places"));
                  },
                }
              : {})}
          >
            {inProject ? (current?.name ?? "") : orgName}
          </PhoneNav.Place>
        )
      }
      search={
        <PhoneNav.Search
          label={t("common.search", "Search")}
          value={query}
          onValueChange={setQuery}
          onSubmit={() => {
            const found = first.current;
            if (!found) return;
            if (!found.stays) leave();
            found.open();
            if (!found.stays) close();
          }}
          onFocus={() => preload(search)}
        />
      }
      areas={
        <>
          {org && <PhoneNav.Area label={t("shell.area.home", "Home")} icon={icons.home} active={shown === "home"} onClick={() => show("home")} />}
          {projectArea && (
            <PhoneNav.Area label={t("common.project", "Project")} icon={icons.project} active={shown === "project"} onClick={() => show("project")} />
          )}
          <PhoneNav.Area
            label={t("common.settings", "Settings")}
            icon={icons.settings}
            mark={marks.updates}
            active={inSettings}
            onClick={() => show("settings")}
          />
          <PhoneNav.Area label={t("shell.menu.help", "Help")} icon={icons.help} href={docsPage("/")} />
        </>
      }
    >
      {searching ? (
        <Search query={query} onFirst={keep} onSaid={setSaid} onPlaces={places} />
      ) : elsewhere === "settings" && org ? (
        <Organizations current={org} settings />
      ) : elsewhere && org ? (
        <Elsewhere org={org} project={project} asked={asked} inProject={inProject} />
      ) : inSettings ? (
        <SettingsPages org={org} marks={marks} onSwitch={memberships.length > 1 ? () => setElsewhere("settings") : undefined} />
      ) : inProject ? (
        <ProjectPages org={org} project={project} marks={marks} />
      ) : shown === "project" && projectArea ? (
        // Which project it is, the list has yet to say.
        <PhoneNav.Group>
          <Arriving asked={asked} rows={5} />
        </PhoneNav.Group>
      ) : (
        <HomePages org={org} asked={asked} marks={marks} />
      )}
    </PhoneNav>
  );
}

function ProjectPages({ org, project, marks }: { org: string; project: string; marks: MarkedPages }) {
  const pages = useProjectPages(org, project);
  const session = useSession();
  // Asked for here: the menu can show a project no page has opened yet.
  useQuery(projectRightsQuery(session, org, project));
  const pathname = useLocation({ select: (l) => l.pathname });
  const base = projectPath(org, project);
  return PROJECT_GROUPS.map((group) => {
    const own = pages.filter((p) => p.group === group.id);
    if (!own.length) return null;
    return (
      <PhoneNav.Group key={group.id} label={group.label?.()} shape="tiles">
        {own.map((p) => {
          const href = p.path ? `${base}/${p.path}` : base;
          return (
            <PhoneNav.Item
              key={p.id}
              icon={p.icon}
              href={p.id === "limits" && marks.limits ? `${href}?sort=used` : href}
              active={p.path ? isUnder(pathname, href) : at(pathname, href)}
              mark={p.id === "limits" ? marks.limits : p.id === "keys" ? marks.keys : undefined}
            >
              {p.label()}
            </PhoneNav.Item>
          );
        })}
      </PhoneNav.Group>
    );
  });
}

type Asked = Pick<UseQueryResult<ProjectView[]>, "data" | "isError" | "isFetching" | "refetch">;

/** In place of the projects: rows while they load, or that they couldn't, with another try. */
function Arriving({ asked, rows }: { asked: Asked; rows: number }) {
  if (asked.data) return null;
  if (!asked.isError || asked.isFetching) return <PhoneNav.Loading rows={rows} />;
  return (
    <PhoneNav.Item icon={icons.warning} hint={t("common.tryAgain", "Try again")} stays onClick={() => void asked.refetch()}>
      {t("shell.menu.projectsFailed", "Projects couldn't load")}
    </PhoneNav.Item>
  );
}

function HomePages({ org, asked, marks }: { org: string; asked: Asked; marks: MarkedPages }) {
  const rights = useOrgRights(org);
  const pathname = useLocation({ select: (l) => l.pathname });
  const base = orgPath(org);
  return (
    <>
      <PhoneNav.Group shape="tiles">
        {ORG_AREA_PAGES.filter((p) => p.id !== "projects" && rights.has(p.right)).map((p) => {
          const href = p.path ? `${base}/${p.path}` : base;
          return (
            <PhoneNav.Item
              key={p.id}
              icon={p.icon}
              href={href}
              active={p.subpages ? isUnder(pathname, href) : at(pathname, href)}
              mark={p.id === "providers" ? marks.providers : undefined}
            >
              {p.label()}
            </PhoneNav.Item>
          );
        })}
      </PhoneNav.Group>
      <Projects org={org} asked={asked} />
    </>
  );
}

/** The projects, few enough that what stands under them stays in sight, and the way to all of them. */
function Projects({
  org,
  asked,
  current,
  onSwitch,
}: {
  org: string;
  asked: Asked;
  current?: string | undefined;
  onSwitch?: ((project: string) => void) | undefined;
}) {
  const listed = asked.data;
  const rights = useOrgRights(org);
  const pinned = usePinnedProjects(useSession().user.id);
  const recent = useRecentProjects();
  const pathname = useLocation({ select: (l) => l.pathname });
  const [known] = useState(lastProjectRows);
  const projects = shownProjects(listed ?? [], pinned, recent, PROJECTS_AT_MOST);
  const href = `${orgPath(org)}/projects`;
  if (!rights.has("org.view") && !listed?.length) return null;
  return (
    <PhoneNav.Group label={t("common.projects", "Projects")}>
      <Arriving asked={asked} rows={known > PROJECTS_AT_MOST ? 5 : known} />
      {projects.map((p) => (
        <PhoneNav.Item
          key={p.id}
          leading={<ProjectPicture org={org} project={p} />}
          href={projectPath(org, p.id)}
          active={p.id === current}
          {...(onSwitch ? { onSelect: () => onSwitch(p.id) } : {})}
        >
          {p.name}
        </PhoneNav.Item>
      ))}
      {listed?.length === 0 && rights.has("projects.create") ? (
        <PhoneNav.Item icon={icons.add} href={`${href}?create=true`}>
          {t("shell.create.project", "Create project")}
        </PhoneNav.Item>
      ) : (
        rights.has("org.view") && (
          <PhoneNav.Item quiet icon={icons.project} href={href} active={at(pathname, href)}>
            {listed && projects.length < listed.length
              ? t("shell.allProjectsCount", "All {count} projects", { count: formatNumber(listed.length) })
              : t("shell.allProjects", "All projects")}
          </PhoneNav.Item>
        )
      )}
    </PhoneNav.Group>
  );
}

function SettingsTiles({ group, marks }: { group: SettingsGroup; marks: MarkedPages }) {
  const pathname = useLocation({ select: (l) => l.pathname });
  return group.pages.map((p) => {
    const href = settingsPath(group, p);
    return (
      <PhoneNav.Item key={p.id} icon={p.icon} href={href} active={isUnder(pathname, href)} mark={p.id === "updates" ? marks.updates : undefined}>
        {p.label()}
      </PhoneNav.Item>
    );
  });
}

/** Every setting, under whose it is, and at the end what else is the person's own beside About. */
function SettingsPages({ org, marks, onSwitch }: { org: string | undefined; marks: MarkedPages; onSwitch: (() => void) | undefined }) {
  const session = useSession();
  const signOut = useSignOut();
  const groups = useSettingsGroups(org);
  const { legal } = session;
  const switchOrg = t("shell.palette.switchOrg", "Switch organization");
  const inOrg = groups.some((g) => g.id === "org");
  return (
    <>
      {groups
        .filter((g) => g.owner)
        .map((g) => (
          <PhoneNav.Group
            key={g.id}
            label={g.owner}
            shape="tiles"
            action={
              g.id === "org" &&
              onSwitch && (
                <Button variant="ghost" size="sm" leadingIcon={icons.swap} aria-label={switchOrg} onClick={onSwitch}>
                  {t("shell.switchInstance", "Switch")}
                </Button>
              )
            }
          >
            <SettingsTiles group={g} marks={marks} />
          </PhoneNav.Group>
        ))}
      <PhoneNav.Group shape="tiles">
        {groups
          .filter((g) => !g.owner)
          .map((g) => (
            <SettingsTiles key={g.id} group={g} marks={marks} />
          ))}
        {!inOrg && onSwitch && (
          <PhoneNav.Item icon={icons.swap} stays onClick={onSwitch}>
            {switchOrg}
          </PhoneNav.Item>
        )}
        {session.feedback && (
          <PhoneNav.Item icon={icons.mail} onClick={openFeedback}>
            {t("shell.feedback", "Send feedback")}
          </PhoneNav.Item>
        )}
        {session.demo && (
          <PhoneNav.Item icon={icons.download} href={docsPage("/self-hosting/installation")} external>
            {t("shell.installKaeso", "Install Kaeso")}
          </PhoneNav.Item>
        )}
        {anyLegalLink(legal) && legal.imprint_url && (
          <PhoneNav.Item icon={icons.legal} href={legal.imprint_url} external>
            {t("shell.legal.imprint", "Legal notice")}
          </PhoneNav.Item>
        )}
        {anyLegalLink(legal) && legal.privacy_url && (
          <PhoneNav.Item icon={icons.security} href={legal.privacy_url} external>
            {t("shell.legal.privacy", "Privacy")}
          </PhoneNav.Item>
        )}
        {!org && session.can_create_orgs && (
          <PhoneNav.Item icon={icons.add} onClick={openCreateOrg}>
            {t("shell.createOrg", "Create organization")}
          </PhoneNav.Item>
        )}
        {desktopShell() && (
          <PhoneNav.Item icon={icons.swap} onClick={switchInstance}>
            {t("shell.switchInstance", "Switch")}
          </PhoneNav.Item>
        )}
        <PhoneNav.Item icon={icons.signOut} onClick={() => void signOut()}>
          {t("shell.signOut", "Sign out")}
        </PhoneNav.Item>
      </PhoneNav.Group>
    </>
  );
}

/** What one opened last and the other places, in the menu instead of a menu of their own over it. */
function Elsewhere({ org, project, asked, inProject }: { org: string; project: string | undefined; asked: Asked; inProject: boolean }) {
  const recent = useShownRecent(org);
  const switchTo = useSwitchProject(org, project ?? "");
  return (
    <>
      {recent.length > 0 && (
        <PhoneNav.Group label={t("shell.palette.recent", "Recent")}>
          {[...recent.filter((r) => r.pinned), ...recent.filter((r) => !r.pinned).slice(0, RECENT_SHOWN)].map((r) => (
            <PhoneNav.Item key={`${r.kind}:${r.id}`} icon={RECENT_ICON[r.kind]} href={r.href}>
              {r.label}
            </PhoneNav.Item>
          ))}
        </PhoneNav.Group>
      )}
      <Organizations current={inProject ? undefined : org} />
      <Projects org={org} asked={asked} {...(inProject ? { current: project, onSwitch: switchTo } : {})} />
    </>
  );
}

/** The person's organizations. From the settings each leads to its own, where the person may open any of them. */
function Organizations({ current, settings = false }: { current: string | undefined; settings?: boolean }) {
  const session = useSession();
  const memberships = useMemberships();
  if (memberships.length < 2 && !session.can_create_orgs) return null;
  const to = (org: string) => {
    const rights = orgRights(session, org);
    const page = settings ? ORG_SETTINGS_PAGES.find((p) => !p.right || rights.has(p.right)) : undefined;
    return page ? `/settings/orgs/${org}/${page.path}` : orgPath(org);
  };
  return (
    <PhoneNav.Group label={t("shell.organizations", "Organizations")}>
      {memberships.map((m) => (
        <PhoneNav.Item
          key={m.org_id}
          leading={<Avatar name={m.org_name} {...(m.org_avatar_url ? { src: m.org_avatar_url } : {})} kind="org" size={20} decorative />}
          href={to(m.org_id)}
          active={m.org_id === current}
        >
          {m.org_name}
        </PhoneNav.Item>
      ))}
      {session.can_create_orgs && (
        <PhoneNav.Item quiet icon={icons.add} onClick={openCreateOrg}>
          {t("shell.createOrg", "Create organization")}
        </PhoneNav.Item>
      )}
    </PhoneNav.Group>
  );
}
