import { forwardRef, useMemo, useState } from "react";
import {
  AppFrame,
  AppSidebar,
  AppSidebarFilter,
  AppSidebarSectionAction,
  Avatar,
  Badge,
  LinkProvider,
  Menu,
  PageHeader,
  icons,
  type IconData,
  type LinkComponentProps,
} from "@logicplanes/kaeso-ui";
import { members, org, projects } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "App sidebar",
  description:
    "An app's navigation in two parts: a narrow rail of its areas that always stays, and beside it the panel of the area shown, one card with the page. The console uses it.",
  group: "Layout",
  entry: "app-sidebar",
  import: "AppSidebar, AppSidebarFilter, AppSidebarSectionAction",
  keyboard: [
    ["[", "Hides and shows the panel"],
    ["Up Down", "Walks the rail or the panel"],
    ["Left Right", "Steps between the rail and the panel, or resizes on the edge"],
    ["Escape", "Closes a panel that came over the page"],
  ],
  a11y: [
    "The area shown has aria-current=true, the current page aria-current=page.",
    "Every tile of the rail is named in words; its tooltip shows the same name and its shortcut.",
    "A hidden panel is inert, so its links leave the tab order; the rail stays in it.",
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
          <AppSidebar.RailSwitcher at="bottom" avatar={<Avatar name={me.name} size={24} decorative />} label={me.name} aria-label="Account and sign out">
            <Menu.Item icon={icons.member}>Account</Menu.Item>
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

function ProjectPanel({ current, project, onProject }: { current: string; project: string; onProject: (id: string) => void }) {
  return (
    <>
      <AppSidebar.Title
        action={<AppSidebar.CollapseToggle />}
        picker={{
          label: "Switch project",
          placeholder: "Search projects",
          options: projects.map((p) => ({ value: p.id, label: p.name, leading: <Avatar name={p.name} kind="org" size={20} decorative /> })),
          value: project,
          onValueChange: onProject,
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
          <AppSidebar.Item icon={icons.key} href="#keys">
            checkout-web
          </AppSidebar.Item>
        </AppSidebar.Section>
      </AppSidebar.Content>
    </>
  );
}

function HomePanel() {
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
          <AppSidebar.Item quiet href="#home" active>
            All projects
          </AppSidebar.Item>
        </AppSidebar.Section>
      </AppSidebar.Content>
    </>
  );
}

function SettingsPanel({ current }: { current: string }) {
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
function Console({ start = "logs" }: { start?: string }) {
  const [current, setCurrent] = useState(start);
  const [project, setProject] = useState(projects[0]!.id);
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
  return (
    <div className="h-560 w-full overflow-hidden rounded-frame shadow-frame">
      <LinkProvider component={Link}>
        <AppSidebar.Provider shortcut={false}>
          <AppFrame
            fill="parent"
            sidebar={
              <AppSidebar
                aria-label="Console"
                area={area}
                rail={<Rail />}
                panel={(shown) =>
                  shown === "home" ? (
                    <HomePanel />
                  ) : shown === "settings" ? (
                    <SettingsPanel current={current} />
                  ) : (
                    <ProjectPanel current={current} project={project} onProject={setProject} />
                  )
                }
              />
            }
          >
            <PageHeader start={<AppFrame.MenuButton />} title={all.find((p) => p.id === current)?.label ?? "Projects"} />
            <AppFrame.Body />
          </AppFrame>
        </AppSidebar.Provider>
      </LinkProvider>
    </div>
  );
}

export const examples = [
  {
    id: "console",
    title: "In the console",
    description:
      "Choose an area in the rail and a page in the panel. Press the area you are in to hide the panel: the rail stays, and resting on an area brings its pages over the page.",
    fn: "Expanded",
    minHeight: 600,
  },
];
export function Expanded() {
  return <Console />;
}

function Still({ loading = false, german = false, force }: { loading?: boolean; german?: boolean; force?: string }) {
  return (
    <div className="h-480 overflow-hidden rounded-frame bg-chrome shadow-frame">
      <AppSidebar.Provider shortcut={false}>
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
