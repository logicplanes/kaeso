import { useEffect, useState } from "react";
import { AppSidebar, AppSidebarMeter, AppFrame, PageHeader, Avatar, Menu, Text, icons, useSidebar, type IconData } from "@logicplanes/kaeso-ui";
import { members, org, projects } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "AppSidebar",
  description:
    "The app's navigation on a desktop, in two tiers: a rail of its areas that always stays, and beside it the area's panel, a tree of 28px rows that fold and remember.",
  group: "Layout",
  entry: "app-sidebar",
  import: "AppSidebar",
  keyboard: [
    ["Up Down", "Move through the rows in view, or along the rail"],
    ["Right", "Open a folded row, or step into an open one"],
    ["Left", "Fold an open row, or step out to the row that holds it"],
    ["Home End", "First and last row"],
    ["[", "Hides and shows the panel"],
  ],
  a11y: [
    "Every fold is a button with aria-expanded; a section is a group named by its label.",
    "The current page has aria-current=page; the current area's square has aria-current and aria-expanded, and its tooltip says Hide sidebar or Show sidebar.",
    "The rail's squares are named by their area; the pictures by who or what they show, with what opening them does as their description.",
    "A hidden panel is inert, so its rows leave the tab order; the rail stays.",
  ],
};

type Page = { id: string; label: string; icon: IconData };
const first: Page[] = [
  { id: "overview", label: "Overview", icon: icons.overview },
  { id: "logs", label: "Request logs", icon: icons.requestLog },
  { id: "playground", label: "Playground", icon: icons.code },
  { id: "keys", label: "API keys", icon: icons.key },
  { id: "models", label: "Models", icon: icons.model },
];
const more: Page[] = [
  { id: "limits", label: "Limits", icon: icons.limit },
  { id: "members", label: "Members", icon: icons.members },
  { id: "settings", label: "Settings", icon: icons.settings },
];
const organization: Page[] = [
  { id: "providers", label: "Providers", icon: icons.provider },
  { id: "mcp", label: "MCP servers", icon: icons.instance },
  { id: "org-members", label: "Members", icon: icons.members },
  { id: "org-limits", label: "Limits", icon: icons.limit },
  { id: "audit", label: "Audit log", icon: icons.audit },
];
const top: Page[] = [
  { id: "org-overview", label: "Overview", icon: icons.overview },
  { id: "analytics", label: "Analytics", icon: icons.usage },
];
const all = [...top, ...organization, ...first, ...more];
const me = members[0]!;

function Tile({ name }: { name: string }) {
  return <Avatar name={name} kind="org" size={20} decorative />;
}

function Rail({ settings = false }: { settings?: boolean }) {
  return (
    <AppSidebar.Rail
      aria-label="Areas"
      head={
        <AppSidebar.RailSwitcher avatar={<Avatar name={org.name} kind="org" size={24} decorative />} label={org.name}>
          <Menu.Group label="Organizations">
            <Menu.RadioGroup value={org.id}>
              <Menu.RadioItem value={org.id} leading={<Avatar name={org.name} kind="org" size={20} decorative />}>
                {org.name}
              </Menu.RadioItem>
            </Menu.RadioGroup>
            <Menu.Item icon={icons.add}>Create organization</Menu.Item>
          </Menu.Group>
          <Menu.Separator />
          <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
        </AppSidebar.RailSwitcher>
      }
      foot={
        <>
          <AppSidebar.RailItem icon={icons.documentation} label="Documentation" href="https://docs.kaeso.app" external />
          <AppSidebarMeter value={0.36} label="December budget" valueLabel="36%" valueText="36%, $32.40 of $90.00" href="#limits" />
          <AppSidebar.RailSwitcher
            at="bottom"
            avatar={<Avatar name={me.name} size={24} decorative />}
            label={me.name}
            caption={me.preset}
            aria-label="Account and sign out"
            header={
              <div className="flex min-w-0 flex-col">
                <Text weight="medium" truncate>
                  {me.name}
                </Text>
                <Text variant="small" tone="secondary" truncate>
                  {me.email}
                </Text>
              </div>
            }
          >
            <Menu.Item icon={icons.settings}>Account settings</Menu.Item>
            <Menu.Separator />
            <Menu.Item icon={icons.signOut}>Sign out</Menu.Item>
          </AppSidebar.RailSwitcher>
        </>
      }
    >
      <AppSidebar.RailItem icon={icons.home} label="Home" href="#home" active={!settings} />
      <AppSidebar.RailItem icon={icons.search} label="Search" shortcut={["mod", "k"]} onClick={() => undefined} />
      <AppSidebar.RailItem icon={icons.settings} label="Settings" href="#settings" active={settings} />
    </AppSidebar.Rail>
  );
}

function Title({ name = org.name }: { name?: string }) {
  return (
    <AppSidebar.Title
      actions={
        <>
          <AppSidebar.TitleButton icon={icons.more} label="Organization actions">
            <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
            <Menu.Separator />
            <Menu.Item icon={icons.sidebar} shortcut={["["]}>
              Hide sidebar
            </Menu.Item>
          </AppSidebar.TitleButton>
          <AppSidebar.TitleButton icon={icons.add} label="New" filled>
            <Menu.Item icon={icons.add} shortcut={["c"]}>
              Create key
            </Menu.Item>
            <Menu.Separator />
            <Menu.Group label={org.name}>
              <Menu.Item icon={icons.add}>Create project</Menu.Item>
              <Menu.Item icon={icons.add}>Invite members</Menu.Item>
            </Menu.Group>
          </AppSidebar.TitleButton>
        </>
      }
    >
      {name}
    </AppSidebar.Title>
  );
}

function Rows({ pages, current, onSelect }: { pages: Page[]; current: string; onSelect: (id: string) => void }) {
  return pages.map((p) => (
    <AppSidebar.Item key={p.id} icon={p.icon} active={current === p.id} onClick={() => onSelect(p.id)}>
      {p.label}
    </AppSidebar.Item>
  ));
}

function Tree({ current, onSelect }: { current: string; onSelect: (id: string) => void }) {
  const inProject = [...first, ...more].some((p) => p.id === current);
  return (
    <AppSidebar.Content>
      <AppSidebar.Group>
        <Rows pages={top} current={current} onSelect={onSelect} />
      </AppSidebar.Group>
      <AppSidebar.Group label="Organization" id="organization">
        <Rows pages={organization} current={current} onSelect={onSelect} />
      </AppSidebar.Group>
      <AppSidebar.Group label="Projects" id="projects">
        {projects.map((p, i) => (
          <AppSidebar.Branch key={p.id} label={p.name} leading={<Tile name={p.name} />} current={i === 0 && inProject}>
            <Rows pages={first} current={i === 0 ? current : ""} onSelect={onSelect} />
            <AppSidebar.Branch label="More" icon={icons.more} flat current={i === 0 && more.some((m) => m.id === current)}>
              <Rows pages={more} current={i === 0 ? current : ""} onSelect={onSelect} />
            </AppSidebar.Branch>
          </AppSidebar.Branch>
        ))}
        <AppSidebar.Item quiet onClick={() => undefined}>
          All projects
        </AppSidebar.Item>
      </AppSidebar.Group>
    </AppSidebar.Content>
  );
}

function Console({ collapsed = false }: { collapsed?: boolean }) {
  const [current, setCurrent] = useState("logs");
  const title = all.find((p) => p.id === current)!.label;
  return (
    <div className="h-640 w-full overflow-hidden rounded-frame shadow-frame">
      <AppSidebar.Provider shortcut={false}>
        <Collapsed on={collapsed} />
        <AppFrame
          fill="parent"
          sidebar={
            <AppSidebar aria-label="Console" rail={<Rail />}>
              <Title />
              <Tree current={current} onSelect={setCurrent} />
            </AppSidebar>
          }
        >
          <PageHeader start={<AppFrame.MenuButton />} title={title} />
          <AppFrame.Body />
        </AppFrame>
      </AppSidebar.Provider>
    </div>
  );
}

function Collapsed({ on }: { on: boolean }) {
  const { setCollapsed } = useSidebar();
  useEffect(() => {
    if (on) setCollapsed(true, { animate: false });
  }, [on, setCollapsed]);
  return null;
}

export const examples = [
  {
    id: "console",
    title: "In the console",
    description:
      "Click a row to move the current page; fold a section, a project or More from its row. The current area's square in the rail hides the panel, and so do the edge and [.",
    fn: "Expanded",
    minHeight: 680,
  },
  { id: "collapsed", title: "Panel hidden", description: "The rail alone: its current area's square brings the panel back.", fn: "Hidden", minHeight: 680 },
];
export function Expanded() {
  return <Console />;
}
export function Hidden() {
  return <Console collapsed />;
}

function Still({ name, german = false }: { name?: string; german?: boolean }) {
  return (
    <div className="h-640 overflow-hidden rounded-frame shadow-frame">
      <AppSidebar.Provider shortcut={false}>
        <AppSidebar aria-label="Console" resizable={false} rail={<Rail />}>
          <Title {...(name ? { name } : {})} />
          <AppSidebar.Content>
            <AppSidebar.Group>
              <AppSidebar.Item icon={icons.overview} active>
                {german ? "Übersicht" : "Overview"}
              </AppSidebar.Item>
              <AppSidebar.Item icon={icons.usage} data-force="hover">
                {german ? "Analysen" : "Analytics"}
              </AppSidebar.Item>
              <AppSidebar.Item icon={icons.update} data-force="focus" tag={german ? "Neu" : "New"}>
                {german ? "Aktualisierungen" : "Updates"}
              </AppSidebar.Item>
            </AppSidebar.Group>
            <AppSidebar.Group label={german ? "Organisation" : "Organization"} defaultOpen={false}>
              <AppSidebar.Item icon={icons.provider}>Providers</AppSidebar.Item>
            </AppSidebar.Group>
            <AppSidebar.Group label={german ? "Projekte" : "Projects"}>
              <AppSidebar.Branch
                label={german ? "Bestellassistent für den Kundendienst" : projects[0]!.name}
                leading={<Tile name={projects[0]!.name} />}
                defaultOpen
              >
                <AppSidebar.Item icon={icons.requestLog} count={128}>
                  {german ? "Anfrageprotokolle" : "Request logs"}
                </AppSidebar.Item>
                <AppSidebar.Branch label={german ? "Mehr" : "More"} icon={icons.more} flat data-force="hover">
                  <AppSidebar.Item icon={icons.limit}>Limits</AppSidebar.Item>
                </AppSidebar.Branch>
              </AppSidebar.Branch>
              <AppSidebar.Branch label={projects[1]!.name} leading={<Tile name={projects[1]!.name} />}>
                <AppSidebar.Item icon={icons.overview}>Overview</AppSidebar.Item>
              </AppSidebar.Branch>
            </AppSidebar.Group>
            <AppSidebar.Loading rows={2} />
          </AppSidebar.Content>
        </AppSidebar>
      </AppSidebar.Provider>
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="Rows: current, hover, focus, a tag, a folded section, a branch open and closed, loading">
        <div className="flex">
          <Still />
        </div>
      </StateSection>
      <StateSection title="A long German organization and project name">
        <div className="flex">
          <Still german name="Nordwind Forschungs- und Entwicklungslabore" />
        </div>
      </StateSection>
      <StateSection title="The budget near and over its limit">
        <div className="flex gap-24">
          <AppSidebarMeter value={0.86} label="December budget" valueLabel="86%" valueText="86%, $77.40 of $90.00" />
          <AppSidebarMeter value={1.1} label="December budget" valueLabel="110%" valueText="110%, $99.00 of $90.00" />
        </div>
      </StateSection>
    </>
  );
}
