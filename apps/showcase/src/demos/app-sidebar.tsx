import { forwardRef, useMemo, useState, type ReactNode } from "react";
import {
  AppFrame,
  AppSidebar,
  AppSidebarFilter,
  AppSidebarSectionAction,
  Avatar,
  Badge,
  Empty,
  LinkProvider,
  List,
  Menu,
  PageHeader,
  icons,
  useSidebar,
  type IconData,
  type LinkComponentProps,
} from "@logicplanes/kaeso-ui";
import { auditEvents, keys, makeLogs, members, models, org, projects } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "App sidebar",
  description:
    "The navigation of an app with several areas, such as Kaeso's console: a rail of the areas that is always there, and beside it the pages of the one people are in.",
  group: "Frame",
  entry: "app-sidebar",
  import: "AppSidebar, AppSidebarFilter, AppSidebarSectionAction",
  keyboard: [
    ["[", "Hides and shows the panel"],
    ["Up Down", "Walks the rail or the panel"],
    ["Left Right", "Steps between the rail and the panel, or resizes on the edge"],
    ["Escape", "Closes a panel that came over the page"],
  ],
  a11y: [
    "The area the page is in has aria-current=true, the page aria-current=page.",
    "Every tile of the rail is named in words; its tooltip shows the same name and its shortcut.",
    "A hidden panel is inert, so its links leave the tab order; the rail stays in it.",
  ],
  instead: [
    { when: "A site or an app with one area, such as documentation", use: "sidebar" },
    { when: "The same navigation on a phone", use: "phone-nav" },
    { when: "The views of one page", use: "tabs" },
  ],
};

type Page = { id: string; label: string; icon: IconData };
const daily: Page[] = [
  { id: "overview", label: "Overview", icon: icons.overview },
  { id: "analytics", label: "Analytics", icon: icons.usage },
  { id: "logs", label: "Request logs", icon: icons.requestLog },
];
const gateway: Page[] = [
  { id: "keys", label: "API keys", icon: icons.key },
  { id: "models", label: "Models", icon: icons.model },
  { id: "limits", label: "Limits", icon: icons.limit },
];
const settings: Page[] = [
  { id: "members", label: "Members", icon: icons.members },
  { id: "audit-log", label: "Audit log", icon: icons.audit },
  { id: "general", label: "General", icon: icons.settings },
];
const all = [...daily, ...gateway, ...settings];
const rows: Record<string, { id: string; title: string; subtitle?: string }[]> = {
  home: projects.map((p) => ({ id: p.id, title: p.name, subtitle: `${p.keys} keys, ${p.models} models` })),
  logs: makeLogs(8).map((l) => ({ id: l.id, title: l.model, subtitle: l.key })),
  keys: keys.slice(0, 5).map((k) => ({ id: k.id, title: k.name, subtitle: k.owner })),
  models: models.slice(0, 6).map((m) => ({ id: m.id, title: m.name, subtitle: m.model })),
  members: members.map((m) => ({ id: m.id, title: m.name, subtitle: m.email })),
  "audit-log": auditEvents.map((e) => ({ id: e.id, title: e.title })),
};

function Pages({ pages, current }: { pages: Page[]; current: string }) {
  return pages.map((p) => (
    <AppSidebar.Item key={p.id} icon={p.icon} href={`#${p.id}`} active={current === p.id}>
      {p.label}
    </AppSidebar.Item>
  ));
}

function Rail({ force }: { force?: string }) {
  const me = members[0]!;
  return (
    <AppSidebar.Rail
      head={
        <>
          <AppSidebar.RailSwitcher
            avatar={<Avatar name={org.name} kind="org" size={24} decorative />}
            label={org.name}
            switches
            {...(force ? { "data-force": force } : {})}
          >
            <Menu.Item icon={icons.check}>{org.name}</Menu.Item>
            <Menu.Item>Southwind Retail</Menu.Item>
          </AppSidebar.RailSwitcher>
          <AppSidebar.RailItem icon={icons.search} label="Search" shortcut={["mod", "k"]} />
        </>
      }
      foot={
        <>
          <AppSidebar.RailItem icon={icons.help} label="Documentation" href="https://docs.kaeso.app" external />
          <AppSidebar.RailSwitcher at="bottom" avatar={<Avatar name={me.name} size={24} decorative />} label={me.name} aria-label="Settings and sign out">
            <Menu.Item icon={icons.settings}>Settings</Menu.Item>
            <Menu.Item icon={icons.signOut}>Sign out</Menu.Item>
          </AppSidebar.RailSwitcher>
        </>
      }
    >
      <AppSidebar.RailItem icon={icons.home} label="Home" href="#home" area="home" {...(force ? { "data-force": force } : {})} />
      <AppSidebar.RailItem icon={icons.project} label="Project" href="#overview" area="project" />
      <AppSidebar.RailItem icon={icons.settings} label="Settings" href="#general" area="settings" mark="a new version is ready" />
    </AppSidebar.Rail>
  );
}

function ProjectPanel({ current = "keys" }: { current?: string }) {
  const [project, setProject] = useState(projects[0]!.id);
  return (
    <>
      <AppSidebar.Title
        action={<AppSidebar.CollapseToggle />}
        picker={{
          label: "Switch project",
          placeholder: "Search projects",
          options: projects.map((p) => ({ value: p.id, label: p.name, leading: <Avatar name={p.name} kind="org" size={20} decorative /> })),
          value: project,
          onValueChange: setProject,
        }}
      >
        {projects.find((p) => p.id === project)!.name}
      </AppSidebar.Title>
      <AppSidebar.Content>
        <AppSidebar.Section>
          <Pages pages={daily} current={current} />
        </AppSidebar.Section>
        <AppSidebar.Section
          label="Gateway"
          action={
            <AppSidebarSectionAction icon={icons.add} label="Create">
              <Menu.Item icon={icons.key}>Create key</Menu.Item>
              <Menu.Item icon={icons.limit}>Add limit</Menu.Item>
            </AppSidebarSectionAction>
          }
        >
          <Pages pages={gateway} current={current} />
        </AppSidebar.Section>
        <AppSidebar.Section label="Recent" id="recent">
          <AppSidebar.Item icon={icons.key} href="#keys" menu={<Menu.Item icon={icons.copy}>Copy link</Menu.Item>}>
            checkout-web
          </AppSidebar.Item>
        </AppSidebar.Section>
      </AppSidebar.Content>
    </>
  );
}

function HomePanel({ current }: { current: string }) {
  return (
    <>
      <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{org.name}</AppSidebar.Title>
      <AppSidebar.Content>
        <AppSidebar.Section label="Projects" id="projects" action={<AppSidebarSectionAction icon={icons.add} label="Create project" />}>
          {projects.map((p) => (
            <AppSidebar.Item key={p.id} leading={<Avatar name={p.name} kind="org" size={20} decorative />} href="#overview">
              {p.name}
            </AppSidebar.Item>
          ))}
          <AppSidebar.Item quiet href="#home" active={current === "home"}>
            All projects
          </AppSidebar.Item>
        </AppSidebar.Section>
      </AppSidebar.Content>
    </>
  );
}

function SettingsPanel({ current = "members" }: { current?: string }) {
  const [query, setQuery] = useState("");
  const found = settings.filter((p) => p.label.toLowerCase().includes(query.trim().toLowerCase()));
  return (
    <>
      <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{org.name}</AppSidebar.Title>
      <AppSidebarFilter label="Search settings" value={query} onChange={(e) => setQuery(e.target.value)} onClear={() => setQuery("")} />
      <AppSidebar.Content>
        <AppSidebar.Section>
          <Pages pages={found} current={current} />
          {!found.length && <AppSidebar.Note>No settings match</AppSidebar.Note>}
        </AppSidebar.Section>
      </AppSidebar.Content>
    </>
  );
}

// The demo has no pages to go to: its links only move the current one.
function useDemoPages(start: string) {
  const [current, setCurrent] = useState(start);
  const Link = useMemo(
    () =>
      forwardRef<HTMLAnchorElement, LinkComponentProps>(function DemoLink({ href, onClick, ...props }, ref) {
        return (
          <a
            ref={ref}
            href={href}
            {...props}
            onClick={(e) => {
              onClick?.(e);
              e.preventDefault();
              setCurrent(href.slice(1));
            }}
          />
        );
      }),
    [],
  );
  const area = current === "home" ? "home" : settings.some((p) => p.id === current) ? "settings" : "project";
  return { current, area, Link, title: all.find((p) => p.id === current)?.label ?? "Projects" };
}

const panelOf = (current: string) => (shown: string) =>
  shown === "home" ? <HomePanel current={current} /> : shown === "settings" ? <SettingsPanel current={current} /> : <ProjectPanel current={current} />;

function Rows({ current, title }: { current: string; title: string }) {
  return rows[current] ? <List aria-label={title} items={rows[current]} /> : <Empty size="compact" title="This page is not part of the example" />;
}

export const examples = [{ id: "console", title: "In the console", fn: "Expanded", minHeight: 600 }];
export function Expanded() {
  const { current, area, Link, title } = useDemoPages("logs");
  return (
    <div className="h-560 w-full overflow-hidden rounded-frame shadow-frame">
      <LinkProvider component={Link}>
        <AppSidebar.Provider shortcut={false}>
          <AppFrame fill="parent" sidebar={<AppSidebar aria-label="Console" area={area} page={current} rail={<Rail />} panel={panelOf(current)} />}>
            <PageHeader start={<AppFrame.MenuButton />} title={title} />
            <AppFrame.Body padding="list" tabIndex={0} role="region" aria-label={title}>
              <Rows current={current} title={title} />
            </AppFrame.Body>
          </AppFrame>
        </AppSidebar.Provider>
      </LinkProvider>
    </div>
  );
}

export const kinds = [
  { name: "A name that opens a list", says: "where people switch between places of one kind, such as projects", fn: "Places" },
  { name: "A name with a filter", says: "for an area with many pages, such as the settings", fn: "Filtered" },
  { name: "The rail alone", says: "once people put the panel away; an area's pages then come over the page", fn: "PutAway", wide: true },
];
export const conditions = [
  { name: "Something waits there", fn: "Waits" },
  { name: "Loading", fn: "Loading" },
];

// Without a page beside it, and there in a small window too.
function Picture({ start, children }: { start: string; children?: ReactNode }) {
  const { current, area, Link } = useDemoPages(start);
  return (
    <div className="h-400 overflow-hidden rounded-frame bg-chrome shadow-frame">
      <LinkProvider component={Link}>
        <AppSidebar.Provider shortcut={false} hideBelow={0}>
          <AppSidebar aria-label="Console" area={area} resizable={false} rail={<Rail />} panel={children ? () => children : panelOf(current)} />
        </AppSidebar.Provider>
      </LinkProvider>
    </div>
  );
}
export function Places() {
  return <Picture start="keys" />;
}
export function Filtered() {
  return <Picture start="members" />;
}
function BringBack() {
  return useSidebar().collapsed ? <AppSidebar.CollapseToggle /> : null;
}
export function PutAway() {
  const { current, area, Link, title } = useDemoPages("logs");
  return (
    <div className="flex h-360 w-full overflow-hidden rounded-frame bg-chrome shadow-frame">
      <LinkProvider component={Link}>
        <AppSidebar.Provider shortcut={false} hideBelow={10_000}>
          <AppSidebar aria-label="Console" area={area} page={current} rail={<Rail />} panel={panelOf(current)} />
          <div className="my-8 me-8 min-w-0 flex-1 overflow-hidden rounded-panel bg-panel shadow-panel">
            <PageHeader start={<BringBack />} title={title} />
            <Rows current={current} title={title} />
          </div>
        </AppSidebar.Provider>
      </LinkProvider>
    </div>
  );
}
export function Waits() {
  return (
    <Picture start="keys">
      <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{projects[0]!.name}</AppSidebar.Title>
      <AppSidebar.Content>
        <AppSidebar.Section label="Gateway">
          <AppSidebar.Item icon={icons.key} href="#keys" mark="a key expires soon">
            API keys
          </AppSidebar.Item>
          <AppSidebar.Item icon={icons.model} href="#models" active>
            Models
          </AppSidebar.Item>
          <AppSidebar.Item icon={icons.update} href="#updates" trailing={<Badge tone="info">New</Badge>}>
            Updates
          </AppSidebar.Item>
        </AppSidebar.Section>
        <AppSidebar.Section label="Recent">
          <AppSidebar.Note>Nothing opened yet</AppSidebar.Note>
        </AppSidebar.Section>
      </AppSidebar.Content>
    </Picture>
  );
}
export function Loading() {
  return (
    <Picture start="keys">
      <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{undefined}</AppSidebar.Title>
      <AppSidebar.Content>
        <AppSidebar.Section>
          <AppSidebar.Loading rows={5} />
        </AppSidebar.Section>
      </AppSidebar.Content>
    </Picture>
  );
}

function Still({ loading = false, german = false, force }: { loading?: boolean; german?: boolean; force?: string }) {
  return (
    <div className="h-480 overflow-hidden rounded-frame bg-chrome shadow-frame">
      <AppSidebar.Provider shortcut={false} hideBelow={0}>
        <AppSidebar
          aria-label="Console"
          area={loading ? "home" : "project"}
          resizable={false}
          rail={<Rail {...(force ? { force } : {})} />}
          panel={() => (
            <>
              <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>
                {loading ? undefined : german ? "Kundenservice und Rückfragenbearbeitung" : projects[0]!.name}
              </AppSidebar.Title>
              <AppSidebar.Content>
                <AppSidebar.Section label={german ? "Organisationseinstellungen und Verwaltung" : "Gateway"}>
                  {loading ? (
                    <AppSidebar.Loading rows={4} />
                  ) : (
                    <>
                      <AppSidebar.Item icon={icons.requestLog} href="#logs" active>
                        {german ? "Anfrageprotokolle und Nutzungsauswertungen" : "Request logs"}
                      </AppSidebar.Item>
                      <AppSidebar.Item icon={icons.key} href="#keys" data-force="hover" mark={german ? "ein Schlüssel läuft ab" : "a key expires soon"}>
                        {german ? "Schlüssel für Dienstkonten" : "API keys"}
                      </AppSidebar.Item>
                      <AppSidebar.Item icon={icons.model} href="#models" data-force="focus">
                        {german ? "Modelle" : "Models"}
                      </AppSidebar.Item>
                      <AppSidebar.Item icon={icons.update} href="#updates" trailing={<Badge tone="info">{german ? "Neu" : "New"}</Badge>}>
                        Updates
                      </AppSidebar.Item>
                      <AppSidebar.Item quiet href="#all">
                        {german ? "Alle anzeigen" : "Show all"}
                      </AppSidebar.Item>
                    </>
                  )}
                </AppSidebar.Section>
                {!loading && (
                  <AppSidebar.Section label={german ? "Zuletzt geöffnet" : "Recent"}>
                    <AppSidebar.Note>{german ? "Noch nichts geöffnet" : "Nothing opened yet"}</AppSidebar.Note>
                  </AppSidebar.Section>
                )}
              </AppSidebar.Content>
            </>
          )}
        />
      </AppSidebar.Provider>
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="Rows, the rail and loading">
        <div className="flex items-start gap-24">
          <Still force="hover" />
          <Still loading force="focus" />
        </div>
      </StateSection>
      <StateSection title="Long German labels">
        <div className="flex">
          <Still german />
        </div>
      </StateSection>
    </>
  );
}
