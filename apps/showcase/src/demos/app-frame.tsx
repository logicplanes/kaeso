import { useEffect, type ReactNode } from "react";
import { AppFrame, Sidebar, useSidebar, PageHeader, Tabs, Button, Avatar, Empty, FilterRow, List, Badge, Select, Menu, icons } from "@logicplanes/kaeso-ui";
import { members, org } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "AppFrame",
  description: "The console frame: the sidebar on the frame's quiet ground, the content on a panel set 8px inside it and scrolling by itself.",
  group: "Layout",
  entry: "app-frame",
  import: "AppFrame",
  a11y: [
    "The sidebar is a nav landmark and the panel is main.",
    "The first Tab stop is Skip to content, shown only while it has focus; it moves the focus to the panel, so the next Tab reaches the page's first control without passing the navigation.",
    "Below 1024px a bar above the panel shows the wordmark alone at the top left, on the page's gutter and 28px down, and the navigation toggle at the right; the toggle is named Open navigation, says whether the sheet is open (aria-expanded), and takes the focus back when the sheet closes. Without the wordmark, as in the console, the toggle keeps its place at the right.",
    "With phoneLead, as in the console, the organization's switcher takes the wordmark's place in the bar: named by the organization's whole name however far its text is cut, it opens the same menu as the sidebar's switcher, under it, with the same keys.",
    "A collapsed sidebar peeks when its expand button is held under the pointer for 750ms; the peek closes when the pointer leaves for the page, never dims it, and stays inside an embedded frame.",
    "Expanding the sidebar with the button or [ gives the focus back to the item that collapsed it, or to its collapse button.",
  ],
};
function OrgSwitcher({ name }: { name: string }) {
  return (
    <Sidebar.Switcher side="bottom" avatar={<Avatar name={name} kind="org" size={20} decorative />} label={name}>
      <Menu.Group label="Organizations">
        <Menu.Item icon={icons.check}>{name}</Menu.Item>
        <Menu.Item>Southwind Retail</Menu.Item>
      </Menu.Group>
      <Menu.Separator />
      <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
      <Menu.Item icon={icons.add}>Create organization</Menu.Item>
    </Sidebar.Switcher>
  );
}

function MainNav() {
  return (
    <>
      <Sidebar.Group>
        <Sidebar.Item icon={icons.overview}>Overview</Sidebar.Item>
        <Sidebar.Item icon={icons.requestLog} active count={128}>
          Request logs
        </Sidebar.Item>
        <Sidebar.Item icon={icons.usage}>Usage</Sidebar.Item>
      </Sidebar.Group>
      <Sidebar.Group label="Checkout assistant" id="project">
        <Sidebar.Item icon={icons.key}>Keys</Sidebar.Item>
        <Sidebar.Item icon={icons.model}>Models</Sidebar.Item>
        <Sidebar.Item icon={icons.limit}>Limits</Sidebar.Item>
      </Sidebar.Group>
    </>
  );
}

function SettingsNav() {
  return (
    <>
      <Sidebar.BackLink href="#" />
      <Sidebar.Group label="Account">
        <Sidebar.Item icon={icons.member} active>
          Preferences
        </Sidebar.Item>
        <Sidebar.Item icon={icons.security}>Security</Sidebar.Item>
      </Sidebar.Group>
    </>
  );
}

function LogsPage() {
  return (
    <>
      <PageHeader
        start={<AppFrame.MenuButton />}
        title="Request logs"
        tabs={
          <Tabs variant="pill" defaultValue="all">
            <Tabs.List aria-label="Logs">
              <Tabs.Tab value="all">All</Tabs.Tab>
              <Tabs.Tab value="errors">Errors</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        actions={<Button size="sm" icon={icons.displayOptions} aria-label="Display options" variant="secondary" />}
      />
      <AppFrame.Body padding="page">
        <Empty title="No requests yet" description="Send a request with a key and it appears here." actions={<Button variant="primary">Create key</Button>} />
      </AppFrame.Body>
    </>
  );
}

export const examples = [
  { id: "app", title: "App", fn: "App", minHeight: 600 },
  { id: "settings", title: "Settings mode: a settings list", fn: "SettingsMode", minHeight: 600 },
];
export function App() {
  const switcher = <OrgSwitcher name={org.name} />;
  return (
    <div className="h-560 w-full overflow-hidden rounded-frame shadow-frame">
      <Sidebar.Provider shortcut={false}>
        <AppFrame
          fill="parent"
          wordmark={false}
          phoneLead={switcher}
          sidebar={
            <Sidebar aria-label="Main">
              <Sidebar.Brand lead={switcher} wordmark={false}>
                <Sidebar.CollapseToggle />
              </Sidebar.Brand>
              <Sidebar.Content>
                <MainNav />
              </Sidebar.Content>
            </Sidebar>
          }
        >
          <LogsPage />
        </AppFrame>
      </Sidebar.Provider>
    </div>
  );
}
export function SettingsMode() {
  return (
    <div className="h-560 w-full overflow-hidden rounded-frame shadow-frame">
      <Sidebar.Provider shortcut={false}>
        <AppFrame
          fill="parent"
          sidebar={
            <Sidebar aria-label="Main">
              <Sidebar.Brand>
                <Sidebar.CollapseToggle />
              </Sidebar.Brand>
              <Sidebar.Content>
                <SettingsNav />
              </Sidebar.Content>
            </Sidebar>
          }
        >
          <MembersPage />
        </AppFrame>
      </Sidebar.Provider>
    </div>
  );
}
function MembersPage({ empty = false }: { empty?: boolean }) {
  return (
    <AppFrame.Settings
      title="Members"
      description="People in the organization and their rights in it."
      actions={
        <Button size="sm" variant="primary" leadingIcon={icons.add}>
          Invite member
        </Button>
      }
    >
      <FilterRow
        tabs={
          <Tabs variant="pill" defaultValue={empty ? "suspended" : "all"}>
            <Tabs.List aria-label="State">
              <Tabs.Tab value="all">All</Tabs.Tab>
              <Tabs.Tab value="active">Active</Tabs.Tab>
              <Tabs.Tab value="suspended">Suspended</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
      >
        <Select
          aria-label="Preset"
          size="sm"
          defaultValue="all"
          options={[{ value: "all", label: "Every preset" }, ...["Owner", "Admin", "Developer", "Viewer"].map((p) => ({ value: p, label: p }))]}
        />
      </FilterRow>
      <List
        aria-label="Members"
        items={
          empty
            ? []
            : members.map((m) => ({
                id: m.id,
                title: m.name,
                subtitle: m.email,
                leading: <Avatar name={m.name} size={20} decorative />,
                meta: <Badge>{m.preset}</Badge>,
              }))
        }
        empty={<Empty size="md" title="No suspended members" description="Suspended members can't sign in until an owner restores them." />}
      />
    </AppFrame.Settings>
  );
}
function Collapsed({ peek }: { peek: boolean }) {
  const { setCollapsed, setPeeking } = useSidebar();
  useEffect(() => {
    setCollapsed(true, { animate: false });
    if (peek) setPeeking(true);
  }, [peek, setCollapsed, setPeeking]);
  return null;
}

function Frame({
  settings = false,
  page,
  collapsed,
  wordmark = true,
  place,
}: {
  settings?: boolean;
  page?: ReactNode;
  collapsed?: "collapsed" | "peek";
  wordmark?: boolean;
  place?: string;
}) {
  const lead = place ? <OrgSwitcher name={place} /> : undefined;
  return (
    <div className="h-560 w-full overflow-hidden rounded-frame shadow-frame">
      <Sidebar.Provider shortcut={false}>
        <AppFrame
          fill="parent"
          wordmark={wordmark}
          phoneLead={lead}
          sidebar={
            <Sidebar aria-label="Main">
              <Sidebar.Brand lead={lead} wordmark={wordmark}>
                <Sidebar.CollapseToggle />
              </Sidebar.Brand>
              <Sidebar.Content>{settings ? <SettingsNav /> : <MainNav />}</Sidebar.Content>
            </Sidebar>
          }
        >
          {collapsed && <Collapsed peek={collapsed === "peek"} />}
          {page ??
            (settings ? (
              <AppFrame.Settings title="Preferences">
                <p className="mt-24 text-body text-fg-secondary">Settings sections go here.</p>
              </AppFrame.Settings>
            ) : (
              <LogsPage />
            ))}
        </AppFrame>
      </Sidebar.Provider>
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="Frames">
        <div className="flex w-640 flex-col gap-24">
          <Frame />
          <Frame settings />
        </div>
      </StateSection>
      <StateSection title="Without the wordmark, as in the console">
        <div className="flex w-640 flex-col gap-24">
          <Frame wordmark={false} />
        </div>
      </StateSection>
      <StateSection title="The organization's switcher at the top, as in the console">
        <div className="flex w-640 flex-col gap-24">
          <Frame place={org.name} wordmark={false} />
          <Frame place="Northwind Laboratories for Applied Research and Developments" wordmark={false} />
        </div>
      </StateSection>
      <StateSection title="Collapsed, and peeking inside the frame">
        <div className="flex w-640 flex-col gap-24">
          <Frame collapsed="collapsed" />
          <Frame collapsed="peek" />
        </div>
      </StateSection>
      <StateSection title="Settings lists">
        <div className="flex w-640 flex-col gap-24">
          <Frame settings page={<MembersPage />} />
          <Frame settings page={<MembersPage empty />} />
        </div>
      </StateSection>
    </>
  );
}
