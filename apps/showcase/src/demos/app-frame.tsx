import { forwardRef, useEffect, useMemo, useState, type ReactNode } from "react";
import {
  AppFrame,
  AppSidebar,
  Avatar,
  Badge,
  Button,
  DataTable,
  Dashboard,
  DashboardCell,
  Empty,
  Heading,
  Input,
  LinkProvider,
  List,
  Menu,
  MetricTabs,
  PageHeader,
  Section,
  Select,
  SettingsGroup,
  SettingsRow,
  Sidebar,
  StatusCode,
  Switch,
  Tabs,
  Text,
  TimeseriesChart,
  Toolbar,
  col,
  icons,
  useSidebar,
  type ColumnDef,
  type IconData,
  type LinkComponentProps,
} from "@logicplanes/kaeso-ui";
import { NOW, keys, makeLogs, members, models, org, type LogRow } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "AppFrame",
  description:
    "What every page of an app stands in: the navigation at its side and the page on a panel of its own; on a phone, one bar that opens the navigation.",
  group: "Frame",
  entry: "app-frame",
  import: "AppFrame",
  keyboard: [
    ["Tab", "First leads to Skip to content"],
    ["Space Page Down", "Scrolls the page, also when nothing in it has the focus"],
    ["[", "Hides and shows the navigation"],
  ],
  a11y: [
    "The navigation is a nav landmark and the page is main.",
    "The first Tab stop is Skip to content, shown only while it has focus; it moves the focus to the page, so the next Tab reaches the page's first control without passing the navigation.",
    "Where no sidebar stands beside the page, its header is the one bar: the menu button first, named Open navigation, which says whether the navigation is open (aria-expanded) and takes the focus back when it closes, then the title, the page's only h1.",
    "A page whose header doesn't start with the menu button gets a bar from the frame, with the same button at its end; so does every page of a frame with phoneLead or phoneActions.",
    "A hidden sidebar shows over the page while the pointer rests on the button that brings it back; it never dims the page and goes when the pointer leaves it.",
    "Bringing the sidebar back with that button or [ gives the focus back to the item that hid it, or to its own button.",
  ],
  instead: [
    { when: "The navigation itself, for an app with several areas", use: "app-sidebar" },
    { when: "The navigation itself, for one area such as documentation", use: "sidebar" },
    { when: "A page's name, tabs and actions", use: "page-header" },
    { when: "Something beside a list, such as one request", use: "sheet" },
  ],
};

type Page = { id: string; label: string; icon: IconData };
const project: Page[] = [
  { id: "overview", label: "Overview", icon: icons.overview },
  { id: "logs", label: "Request logs", icon: icons.requestLog },
  { id: "keys", label: "API keys", icon: icons.key },
  { id: "models", label: "Models", icon: icons.model },
];
const settings: Page[] = [
  { id: "general", label: "General", icon: icons.settings },
  { id: "members", label: "Members", icon: icons.members },
];

// The demos have no pages to go to: their links only move the current one.
function useDemoPages(first: string) {
  const [current, setCurrent] = useState(first);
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
  return { current, Link };
}

function ConsoleNav({ current }: { current: string }) {
  const pages = (shown: string) => (shown === "settings" ? settings : project);
  return (
    <AppSidebar
      aria-label="Console"
      area={settings.some((p) => p.id === current) ? "settings" : "project"}
      page={current}
      rail={
        <AppSidebar.Rail
          head={
            <AppSidebar.RailSwitcher avatar={<Avatar name={org.name} kind="org" size={24} decorative />} label={org.name} switches>
              <Menu.Item icon={icons.check}>{org.name}</Menu.Item>
              <Menu.Item>Southwind Retail</Menu.Item>
            </AppSidebar.RailSwitcher>
          }
        >
          <AppSidebar.RailItem icon={icons.project} label="Project" href="#logs" area="project" />
          <AppSidebar.RailItem icon={icons.settings} label="Settings" href="#general" area="settings" />
        </AppSidebar.Rail>
      }
      panel={(shown) => (
        <>
          <AppSidebar.Title action={<AppSidebar.CollapseToggle />}>{shown === "settings" ? org.name : "Checkout assistant"}</AppSidebar.Title>
          <AppSidebar.Content>
            <AppSidebar.Section>
              {pages(shown).map((p) => (
                <AppSidebar.Item key={p.id} icon={p.icon} href={`#${p.id}`} active={current === p.id}>
                  {p.label}
                </AppSidebar.Item>
              ))}
            </AppSidebar.Section>
          </AppSidebar.Content>
        </>
      )}
    />
  );
}

const columns: ColumnDef<LogRow, any>[] = [
  col.relative({ id: "time", header: "Time", size: 112, priority: 2 }, (r) => r.time, { now: NOW }),
  col.custom(
    { id: "status", header: "Status", size: 80, priority: 1 },
    (r) => r.status,
    (v) => <StatusCode code={v} />,
  ),
  col.text({ id: "model", header: "Model", size: 160, priority: 1, grow: true }, (r) => r.model),
  col.text({ id: "key", header: "Key", size: 136, priority: 3 }, (r) => r.key),
  col.duration({ id: "latency", header: "Duration", size: 96, priority: 2 }, (r) => r.latencyMs),
];

function LogsPage() {
  const [shown, setShown] = useState("all");
  const [query, setQuery] = useState("");
  const rows = makeLogs(40).filter((l) => (shown === "all" || l.status >= 400) && `${l.model} ${l.key}`.includes(query.trim().toLowerCase()));
  return (
    <>
      <PageHeader
        start={<AppFrame.MenuButton />}
        title="Request logs"
        tabs={
          <Tabs variant="pill" value={shown} onValueChange={setShown}>
            <Tabs.List aria-label="Requests">
              <Tabs.Tab value="all">All</Tabs.Tab>
              <Tabs.Tab value="failed">Failed</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        actions={
          <Button size="sm" leadingIcon={icons.download}>
            Export
          </Button>
        }
      />
      <AppFrame.Body
        tabIndex={0}
        role="region"
        aria-label="Request logs"
        top={
          <Toolbar aria-label="Filters">
            <Input
              type="search"
              size="sm"
              aria-label="Search requests"
              placeholder="Model or key"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onClear={() => setQuery("")}
            />
          </Toolbar>
        }
      >
        <DataTable
          aria-label="Requests"
          data={rows}
          columns={columns}
          getRowId={(r) => r.id}
          listOnPhone
          empty={<Empty size="compact" title="No requests match" />}
        />
      </AppFrame.Body>
    </>
  );
}

function ListPage({ title, items }: { title: string; items: { id: string; title: string; subtitle: string }[] }) {
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title={title} />
      <AppFrame.Body padding="list" tabIndex={0} role="region" aria-label={title}>
        <List aria-label={title} items={items} />
      </AppFrame.Body>
    </>
  );
}

function GeneralPage() {
  return (
    <AppFrame.Settings title="General" place={org.name}>
      <Section spacing="settings" title="Organization">
        <SettingsGroup>
          <SettingsRow title="Name" control={<Input size="sm" aria-label="Name" defaultValue={org.name} />} />
          <SettingsRow
            title="Currency"
            description="Spend, prices and budgets show in it."
            control={
              <Select
                size="sm"
                aria-label="Currency"
                defaultValue="usd"
                options={[
                  { value: "usd", label: "USD" },
                  { value: "eur", label: "EUR" },
                ]}
              />
            }
          />
          <SettingsRow title="Require two-factor authentication" control={<Switch aria-label="Require two-factor authentication" defaultChecked />} />
        </SettingsGroup>
      </Section>
    </AppFrame.Settings>
  );
}

function MembersPage({ empty = false }: { empty?: boolean }) {
  return (
    <AppFrame.Settings title="Members" place={org.name}>
      <Toolbar
        action={
          <Button size="sm" variant="primary" leadingIcon={icons.add}>
            Invite member
          </Button>
        }
        tabs={
          <Tabs variant="pill" defaultValue={empty ? "suspended" : "all"}>
            <Tabs.List aria-label="State">
              <Tabs.Tab value="all">All</Tabs.Tab>
              <Tabs.Tab value="suspended">Suspended</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
      />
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

const DAY = 86_400_000;
const requests = [1840, 1910, 2120, 1610, 1730, 1980, 1820, 1860, 2200, 2050, 1880, 1990, 2060, 1940].map((v, i) => ({
  t: Date.UTC(2026, 8, 28) + i * DAY,
  v,
}));

function OverviewPage() {
  return (
    <>
      <PageHeader start={<AppFrame.MenuButton />} title="Overview" />
      <AppFrame.Body padding="cards" tabIndex={0} role="region" aria-label="Overview">
        <Dashboard aria-label="The last 14 days" headingLevel={3}>
          <MetricTabs
            aria-label="Metric to chart"
            value="requests"
            onValueChange={() => {}}
            items={[
              { id: "requests", label: "Requests", value: "26,990", change: { value: 0.06, better: "none" } },
              { id: "cost", label: "Cost", value: "$25.76", change: { value: -0.09, better: "none" } },
              { id: "errors", label: "Error rate", value: "0.7%", change: { value: -0.12, better: "down" } },
            ]}
          />
          <DashboardCell className="@dashboard-12:col-span-12" title="Per day, UTC">
            <TimeseriesChart
              aria-label="Requests per day"
              kind="area"
              hideLegend
              height={120}
              timeZone="UTC"
              series={[{ id: "requests", label: "Requests", color: "var(--k-viz-1)", points: requests }]}
            />
          </DashboardCell>
        </Dashboard>
      </AppFrame.Body>
    </>
  );
}

function pageOf(current: string) {
  if (current === "overview") return <OverviewPage />;
  if (current === "keys") return <ListPage title="API keys" items={keys.map((k) => ({ id: k.id, title: k.name, subtitle: k.owner }))} />;
  if (current === "models") return <ListPage title="Models" items={models.slice(0, 12).map((m) => ({ id: m.id, title: m.name, subtitle: m.model }))} />;
  if (current === "general") return <GeneralPage />;
  if (current === "members") return <MembersPage />;
  return <LogsPage />;
}

export const examples = [{ id: "app", title: "In the console", fn: "App", minHeight: 600 }];
export function App() {
  const { current, Link } = useDemoPages("logs");
  return (
    <div className="h-560 w-full overflow-hidden rounded-frame shadow-frame">
      <LinkProvider component={Link}>
        <AppSidebar.Provider shortcut={false}>
          <AppFrame fill="parent" sidebar={<ConsoleNav current={current} />}>
            {pageOf(current)}
          </AppFrame>
        </AppSidebar.Provider>
      </LinkProvider>
    </div>
  );
}

export const kinds = [
  { name: "An overview", says: "of cards and charts, on the page's margin", fn: "Overview", wide: true },
  { name: "Settings or a form", says: "in one column in the middle, with its name over it", fn: "SettingsMode", wide: true },
  { name: "A page to read", says: "without a header, as in a documentation", fn: "Reading", wide: true },
];
export const conditions = [
  { name: "The navigation is hidden", fn: "Hidden" },
  { name: "The page is still loading", fn: "Loading" },
];

// The rail alone, which leaves the page the room.
function Railed({ start, children }: { start: string; children?: ReactNode }) {
  const { current, Link } = useDemoPages(start);
  return (
    <div className="h-400 w-full overflow-hidden rounded-frame shadow-frame">
      <LinkProvider component={Link}>
        <AppSidebar.Provider shortcut={false} hideBelow={10_000}>
          <AppFrame fill="parent" sidebar={<ConsoleNav current={current} />}>
            {(current === start && children) || pageOf(current)}
          </AppFrame>
        </AppSidebar.Provider>
      </LinkProvider>
    </div>
  );
}
export function Overview() {
  return <Railed start="overview" />;
}
export function SettingsMode() {
  return <Railed start="general" />;
}

const chapters = [
  { id: "limits", label: "How limits work", says: "Every request holds a part of its budget while it runs, and gives back what it didn't need when it ends." },
  { id: "flow", label: "Request flow", says: "A request passes its key, its limits and its guardrails before a provider sees it." },
  { id: "aliases", label: "Aliases", says: "An alias is a name of your own for a model, so an app keeps it when you choose another one." },
];

function DocsFrame({ children }: { children?: ReactNode }) {
  const { current, Link } = useDemoPages("limits");
  const chapter = chapters.find((c) => c.id === current) ?? chapters[0]!;
  return (
    <div className="h-400 w-full overflow-hidden rounded-frame shadow-frame">
      <LinkProvider component={Link}>
        <Sidebar.Provider shortcut={false}>
          <AppFrame
            fill="parent"
            sidebar={
              <Sidebar aria-label="Documentation">
                <Sidebar.Brand>
                  <Sidebar.CollapseToggle />
                </Sidebar.Brand>
                <Sidebar.Content>
                  <Sidebar.Group label="Concepts" collapsible={false}>
                    {chapters.map((c) => (
                      <Sidebar.Item key={c.id} href={`#${c.id}`} active={c === chapter}>
                        {c.label}
                      </Sidebar.Item>
                    ))}
                  </Sidebar.Group>
                </Sidebar.Content>
              </Sidebar>
            }
          >
            {children}
            <AppFrame.Body tabIndex={0} role="region" aria-label={chapter.label}>
              <AppFrame.MenuButton floating />
              <article className="mx-auto flex max-w-480 flex-col gap-16 px-gutter py-56">
                <Heading level={2} size="title-lg">
                  {chapter.label}
                </Heading>
                <Text variant="body-lg" tone="secondary">
                  {chapter.says}
                </Text>
                <Text>
                  A budget can belong to an organization, a project, a member or a single key. The narrowest one that is used up refuses the request, and the
                  answer names it.
                </Text>
                <Text>A rate counts requests or tokens in a minute. Apps that wait as long as the answer asks for get through on their next try.</Text>
              </article>
            </AppFrame.Body>
          </AppFrame>
        </Sidebar.Provider>
      </LinkProvider>
    </div>
  );
}
export function Reading() {
  return <DocsFrame />;
}

function Hide({ peek = false }: { peek?: boolean }) {
  const { setCollapsed, setPeeking } = useSidebar();
  useEffect(() => {
    setCollapsed(true, { animate: false });
    if (peek) setPeeking(true);
  }, [peek, setCollapsed, setPeeking]);
  return null;
}
export function Hidden() {
  return (
    <DocsFrame>
      <Hide />
    </DocsFrame>
  );
}
export function Loading() {
  return (
    <Railed start="logs">
      <PageHeader start={<AppFrame.MenuButton />} title="Request logs" />
      <AppFrame.Body padding="list">
        <List aria-label="Requests" items={[]} loading />
      </AppFrame.Body>
    </Railed>
  );
}

function OrgSwitcher({ name }: { name: string }) {
  return (
    <Sidebar.Switcher side="bottom" avatar={<Avatar name={name} kind="org" size={20} decorative />} label={name}>
      <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
    </Sidebar.Switcher>
  );
}

function Frame({ place, wordmark = true, back = false, children }: { place?: string; wordmark?: boolean; back?: boolean; children: ReactNode }) {
  return (
    <div className="h-440 w-full overflow-hidden rounded-frame shadow-frame">
      <Sidebar.Provider shortcut={false}>
        <AppFrame
          fill="parent"
          wordmark={wordmark}
          sidebar={
            <Sidebar aria-label="Main">
              <Sidebar.Brand lead={place && <OrgSwitcher name={place} />} wordmark={wordmark}>
                <Sidebar.CollapseToggle />
              </Sidebar.Brand>
              <Sidebar.Content>
                {back && (
                  <Sidebar.Group>
                    <Sidebar.Item icon={icons.chevronLeft}>Back to app</Sidebar.Item>
                  </Sidebar.Group>
                )}
                <Sidebar.Group label={back ? "Account" : "Checkout assistant"}>
                  {(back ? settings : project).map((p, i) => (
                    <Sidebar.Item key={p.id} icon={p.icon} active={i === 1}>
                      {p.label}
                    </Sidebar.Item>
                  ))}
                </Sidebar.Group>
              </Sidebar.Content>
            </Sidebar>
          }
        >
          {children}
        </AppFrame>
      </Sidebar.Provider>
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="With the wordmark, without it, and with a place that has a long name">
        <div className="flex w-640 flex-col gap-24">
          <Frame>
            <LogsPage />
          </Frame>
          <Frame wordmark={false}>
            <LogsPage />
          </Frame>
          <Frame wordmark={false} place="Northwind Laboratories for Applied Research and Developments">
            <LogsPage />
          </Frame>
        </div>
      </StateSection>
      <StateSection title="Hidden, and over the page while the pointer rests on its button">
        <div className="flex w-640 flex-col gap-24">
          <Frame>
            <Hide />
            <LogsPage />
          </Frame>
          <Frame>
            <Hide peek />
            <LogsPage />
          </Frame>
        </div>
      </StateSection>
      <StateSection title="Settings">
        <div className="flex w-640 flex-col gap-24">
          <Frame back>
            <GeneralPage />
          </Frame>
          <Frame back>
            <MembersPage />
          </Frame>
          <Frame back>
            <MembersPage empty />
          </Frame>
        </div>
      </StateSection>
    </>
  );
}
