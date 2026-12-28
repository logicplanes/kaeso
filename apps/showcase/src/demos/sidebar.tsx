import { forwardRef, useMemo, useState, type ReactNode } from "react";
import {
  AppFrame,
  Avatar,
  Badge,
  Button,
  Empty,
  Heading,
  Icon,
  LinkProvider,
  List,
  Menu,
  PageHeader,
  Sidebar,
  Text,
  icons,
  type IconData,
  type LinkComponentProps,
} from "@logicplanes/kaeso-ui";
import { makeLogs, members, org, projects } from "~/fixtures/kaeso";
import { StateSection, forceIn } from "~/lib/states";

export const meta = {
  title: "Sidebar",
  description: "The navigation of a site or an app with one area, such as Kaeso's documentation: all its pages in one list, in groups that fold.",
  group: "Frame",
  entry: "sidebar",
  import: "Sidebar",
  keyboard: [
    ["[", "Hides and shows it"],
    ["Left Right", "Resize, on the edge"],
    ["Enter", "Hides it, on the edge"],
  ],
  a11y: [
    "The current page has aria-current=page, and its row is brought into view.",
    "A heading that folds its group says whether it is open; without folding it only names the group.",
    "As icons alone, the names move into tooltips and stay the accessible names.",
    "A hidden sidebar is inert, so its links leave the tab order.",
  ],
  instead: [
    { when: "An app with several areas, such as Kaeso's console", use: "app-sidebar" },
    { when: "The headings of one long page", use: "table-of-contents" },
    { when: "The views of one page", use: "tabs" },
  ],
};

type DocPage = { id: string; label: string; title?: string; says: string };
const start: DocPage = {
  id: "introduction",
  label: "Introduction",
  title: "What is Kaeso",
  says: "Kaeso is an open-source AI gateway you run on your own servers, between your apps and every model provider.",
};
const chapters: { id: string; label: string; pages: DocPage[] }[] = [
  {
    id: "get-started",
    label: "Get started",
    pages: [
      { id: "quick-start", label: "Quick start", says: "Install Kaeso, connect a provider, and send your first request from code or your coding tool." },
      { id: "calling-models", label: "Calling models", says: "Call any model in your project with the OpenAI, Anthropic or Google Gen AI SDK, or with curl." },
    ],
  },
  {
    id: "coding-agents",
    label: "Coding agents",
    pages: [
      {
        id: "claude-code",
        label: "Claude Code",
        title: "Connect Claude Code",
        says: "Connect Claude Code to your install, with any model of your project behind it.",
      },
      {
        id: "codex",
        label: "Codex",
        title: "Connect Codex",
        says: "Connect Codex to your install, give other models its editing tool and see its budget warnings.",
      },
    ],
  },
  {
    id: "concepts",
    label: "Concepts",
    pages: [
      { id: "request-flow", label: "Request flow", says: "Follow a model request through the gateway, and learn which error it gets and what it is charged." },
      { id: "limits", label: "How limits work", says: "What a running request holds against your budgets and rates, and why." },
    ],
  },
  {
    id: "operations",
    label: "Operations",
    pages: [
      {
        id: "backups",
        label: "Backups",
        title: "Backups and master keys",
        says: "Back up the databases and master keys, restore them, and rotate the master key.",
      },
      {
        id: "upgrades",
        label: "Upgrades",
        says: "Choose whether Kaeso installs new releases by itself or when you say, and know what happens while it updates.",
      },
    ],
  },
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
              if (!href.startsWith("#")) return;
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

function DocsNav({ current }: { current: string }) {
  const [query, setQuery] = useState("");
  const words = query.trim().toLowerCase();
  const found = chapters
    .map((c) => ({ ...c, pages: c.pages.filter((p) => `${c.label} ${p.label}`.toLowerCase().includes(words)) }))
    .filter((c) => c.pages.length);
  return (
    <Sidebar aria-label="Documentation">
      <Sidebar.Brand>
        <Sidebar.CollapseToggle />
      </Sidebar.Brand>
      <Sidebar.Filter label="Filter pages" value={query} onChange={(e) => setQuery(e.target.value)} onClear={() => setQuery("")} />
      <Sidebar.Content>
        {!words && (
          <Sidebar.Group>
            <Sidebar.Item href="#introduction" active={current === "introduction"}>
              Introduction
            </Sidebar.Item>
            <Sidebar.Item href="https://kaeso.app/changelog" trailing={<Icon icon={icons.externalLink} size="xs" />}>
              Changelog
            </Sidebar.Item>
          </Sidebar.Group>
        )}
        {found.map((c) => (
          <Sidebar.Group key={c.id} label={c.label} defaultOpen={false} collapsible={!words} current={c.pages.some((p) => p.id === current)}>
            {c.pages.map((p) => (
              <Sidebar.Item key={p.id} href={`#${p.id}`} active={current === p.id}>
                {p.label}
              </Sidebar.Item>
            ))}
          </Sidebar.Group>
        ))}
        {!found.length && (
          <Text tone="secondary" className="px-8">
            No pages match
          </Text>
        )}
      </Sidebar.Content>
    </Sidebar>
  );
}

export const examples = [{ id: "docs", title: "In the documentation", fn: "Documentation", minHeight: 600 }];
export function Documentation() {
  const { current, Link } = useDemoPages("claude-code");
  const page = [start, ...chapters.flatMap((c) => c.pages)].find((p) => p.id === current) ?? start;
  return (
    <div className="h-560 w-full overflow-hidden rounded-frame shadow-frame">
      <LinkProvider component={Link}>
        <Sidebar.Provider shortcut={false}>
          <AppFrame fill="parent" sidebar={<DocsNav current={current} />}>
            <PageHeader start={<AppFrame.MenuButton />} title={page.label} />
            <AppFrame.Body padding="page" tabIndex={0} role="region" aria-label={page.label}>
              <div className="flex max-w-480 flex-col gap-8">
                <Heading level={2} size="title">
                  {page.title ?? page.label}
                </Heading>
                <Text variant="body-lg" tone="secondary">
                  {page.says}
                </Text>
              </div>
            </AppFrame.Body>
          </AppFrame>
        </Sidebar.Provider>
      </LinkProvider>
    </div>
  );
}

export const kinds = [
  { name: "Names with icons", says: "for a small app or tool whose pages people come back to every day", fn: "WithIcons" },
  { name: "The place at its head", says: "where people switch between projects or organizations", fn: "WithPlaces" },
  { name: "Icons alone", says: "for people who know the pages and need the width; each has its name as a tooltip", fn: "Rail", wide: true },
];
export const conditions = [
  { name: "Loading", fn: "Loading" },
  { name: "The organization will be deleted", fn: "Deletion" },
];

type Page = { id: string; label: string; icon: IconData; count?: number };
const daily: Page[] = [
  { id: "overview", label: "Overview", icon: icons.overview },
  { id: "logs", label: "Request logs", icon: icons.requestLog },
  { id: "usage", label: "Usage", icon: icons.usage },
];
const gateway: Page[] = [
  { id: "keys", label: "Keys", icon: icons.key, count: 6 },
  { id: "models", label: "Models", icon: icons.model, count: 12 },
  { id: "limits", label: "Limits", icon: icons.limit },
];

function Pages({ pages, current }: { pages: Page[]; current: string }) {
  return pages.map((p) => (
    <Sidebar.Item key={p.id} icon={p.icon} href={`#${p.id}`} active={current === p.id} {...(p.count === undefined ? {} : { count: p.count })}>
      {p.label}
    </Sidebar.Item>
  ));
}

// Without a page beside it, and there in a small window too.
function Picture({ children }: { children: (current: string) => ReactNode }) {
  const { current, Link } = useDemoPages("logs");
  return (
    <div className="h-440 overflow-hidden rounded-frame bg-chrome shadow-frame">
      <LinkProvider component={Link}>
        <Sidebar.Provider shortcut={false} hideBelow={0}>
          <Sidebar aria-label="Console" resizable={false}>
            {children(current)}
          </Sidebar>
        </Sidebar.Provider>
      </LinkProvider>
    </div>
  );
}

export function WithIcons() {
  return (
    <Picture>
      {(current) => (
        <>
          <Sidebar.Brand />
          <Sidebar.Content>
            <Sidebar.Group>
              <Pages pages={daily} current={current} />
            </Sidebar.Group>
            <Sidebar.Group label="Gateway">
              <Pages pages={gateway} current={current} />
            </Sidebar.Group>
          </Sidebar.Content>
        </>
      )}
    </Picture>
  );
}

function ProjectSwitcher() {
  const [current, setCurrent] = useState(projects[0]!.id);
  const { name } = projects.find((p) => p.id === current)!;
  const picture = (of: string) => <Avatar name={of} kind="org" size={20} decorative />;
  return (
    <Sidebar.Switcher side="bottom" avatar={picture(name)} label={name} aria-label="Switch project">
      <Menu.Group label="Projects">
        <Menu.RadioGroup value={current} onValueChange={setCurrent}>
          {projects.map((p) => (
            <Menu.RadioItem key={p.id} value={p.id} closeOnClick leading={picture(p.name)}>
              {p.name}
            </Menu.RadioItem>
          ))}
        </Menu.RadioGroup>
      </Menu.Group>
    </Sidebar.Switcher>
  );
}

function Account() {
  const me = members[0]!;
  return (
    <Sidebar.Switcher
      avatar={<Avatar name={me.name} size={20} decorative />}
      label={me.name}
      header={<Menu.Header avatar={<Avatar name={me.name} size={40} decorative />} name={me.name} email={me.email} />}
    >
      <Menu.Item icon={icons.member}>Account</Menu.Item>
      <Menu.Item icon={icons.signOut}>Sign out</Menu.Item>
    </Sidebar.Switcher>
  );
}

export function WithPlaces() {
  return (
    <Picture>
      {(current) => (
        <>
          <Sidebar.Brand lead={<ProjectSwitcher />} />
          <Sidebar.Content>
            <Sidebar.Group>
              <Pages pages={daily} current={current} />
            </Sidebar.Group>
            <Sidebar.Group label="Gateway">
              <Pages pages={gateway} current={current} />
            </Sidebar.Group>
          </Sidebar.Content>
          <Sidebar.Footer>
            <Account />
          </Sidebar.Footer>
        </>
      )}
    </Picture>
  );
}

export function Rail() {
  const { current, Link } = useDemoPages("logs");
  const title = [...daily, ...gateway].find((p) => p.id === current)!.label;
  return (
    <div className="flex h-360 w-full overflow-hidden rounded-frame bg-chrome shadow-frame">
      <LinkProvider component={Link}>
        <Sidebar.Provider shortcut={false} defaultRail>
          <Sidebar aria-label="Console" resizable={false}>
            <Sidebar.Brand>
              <Sidebar.RailToggle />
            </Sidebar.Brand>
            <Sidebar.Content>
              <Sidebar.Group>
                <Pages pages={[...daily, ...gateway]} current={current} />
              </Sidebar.Group>
            </Sidebar.Content>
          </Sidebar>
          <div className="my-8 me-8 min-w-0 flex-1 overflow-hidden rounded-panel bg-panel shadow-panel">
            <PageHeader title={title} />
            {current === "logs" ? (
              <List aria-label={title} items={makeLogs(5).map((l) => ({ id: l.id, title: l.model, subtitle: l.key }))} />
            ) : (
              <Empty size="compact" title="This page is not part of the example" />
            )}
          </div>
        </Sidebar.Provider>
      </LinkProvider>
    </div>
  );
}

export function Loading() {
  return (
    <Still foot={<Account />}>
      <Sidebar.Loading rows={6} />
    </Still>
  );
}
export function Deletion() {
  return <Still foot={<OrgSwitcher deletion />} />;
}

function DeletionOrgs() {
  const [current, setCurrent] = useState(org.id);
  return (
    <Menu.Group label="Organizations">
      <Menu.RadioGroup value={current} onValueChange={setCurrent}>
        <Menu.RadioItem
          value={org.id}
          leading={<Avatar name={org.name} kind="org" size={20} decorative />}
          description="Deletion on 20 Oct"
          descriptionTone="danger"
        >
          {org.name}
        </Menu.RadioItem>
        <Menu.RadioItem value="org_01J9Z7" leading={<Avatar name="Southwind Retail" kind="org" size={20} decorative />}>
          Southwind Retail
        </Menu.RadioItem>
      </Menu.RadioGroup>
    </Menu.Group>
  );
}

function OrgSwitcher({ deletion = false, force, name = org.name }: { deletion?: boolean; force?: string; name?: string }) {
  return (
    <Sidebar.Switcher
      avatar={<Avatar name={name} kind="org" size={20} decorative />}
      label={name}
      {...(deletion ? { caption: "Deletion on 20 Oct", captionTone: "danger" as const } : {})}
      {...(force ? { "data-force": force } : {})}
    >
      <DeletionOrgs />
      <Menu.Separator />
      <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
    </Sidebar.Switcher>
  );
}

function Still({ rail = false, foot, children }: { rail?: boolean; foot?: ReactNode; children?: ReactNode }) {
  return (
    <div className="h-480 overflow-hidden rounded-frame bg-chrome shadow-frame">
      <Sidebar.Provider shortcut={false} defaultRail={rail}>
        <Sidebar aria-label="Console" resizable={false}>
          <Sidebar.Brand>{rail && <Sidebar.RailToggle />}</Sidebar.Brand>
          <Sidebar.Content>
            {children ?? (
              <Sidebar.Group>
                <Pages pages={daily} current="logs" />
              </Sidebar.Group>
            )}
          </Sidebar.Content>
          <Sidebar.Footer>{foot ?? <OrgSwitcher />}</Sidebar.Footer>
        </Sidebar>
      </Sidebar.Provider>
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="The switcher's menu">
        <div className="h-320">
          <Menu open>
            <Menu.Trigger>
              <Button data-force="open">Northwind Labs</Button>
            </Menu.Trigger>
            <Menu.Content>
              <DeletionOrgs />
              <Menu.Separator />
              <Menu.Item icon={icons.settings}>Organization settings</Menu.Item>
            </Menu.Content>
          </Menu>
        </div>
      </StateSection>
      <StateSection title="Rows, headings and icons alone">
        <div className="flex items-start gap-24">
          <Still>
            <Sidebar.Group>
              <Sidebar.Item icon={icons.requestLog} active count={128}>
                Request logs
              </Sidebar.Item>
              <Sidebar.Item icon={icons.key} data-force="hover" count={6}>
                Keys
              </Sidebar.Item>
              <Sidebar.Item icon={icons.model} data-force="focus">
                Models
              </Sidebar.Item>
              <Sidebar.Item leading={<Avatar name={projects[1]!.name} kind="org" size={20} decorative />} trailing={<Badge>Default</Badge>}>
                {projects[1]!.name}
              </Sidebar.Item>
            </Sidebar.Group>
            <div ref={forceIn("button[aria-expanded]", "hover")}>
              <Sidebar.Group label="Concepts">
                <Sidebar.Item active>Request flow</Sidebar.Item>
                <Sidebar.Item data-force="hover">How limits work</Sidebar.Item>
                <Sidebar.Item depth={1}>Format translation</Sidebar.Item>
              </Sidebar.Group>
            </div>
            <div ref={forceIn("button[aria-expanded]", "focus")}>
              <Sidebar.Group label="Operations" defaultOpen={false}>
                <Sidebar.Item>Backups</Sidebar.Item>
              </Sidebar.Group>
            </div>
          </Still>
          <Still rail />
        </div>
      </StateSection>
      <StateSection title="Loading and the switcher">
        <div className="flex gap-24">
          <Still foot={<OrgSwitcher force="hover" />}>
            <Sidebar.Loading rows={6} />
          </Still>
          <Still foot={<OrgSwitcher force="open" />} />
        </div>
      </StateSection>
      <StateSection title="Scheduled for deletion">
        <div className="flex gap-24">
          <Still foot={<OrgSwitcher deletion name="Northwind Labs Research and Development" />} />
          <Still rail foot={<OrgSwitcher deletion />} />
        </div>
      </StateSection>
      <StateSection title="Long German labels">
        <div className="flex">
          <Still>
            <Sidebar.Group label="Organisationseinstellungen und Verwaltung">
              <Sidebar.Item icon={icons.overview}>Übersicht</Sidebar.Item>
              <Sidebar.Item icon={icons.requestLog} active>
                Anfrageprotokolle und Nutzungsauswertungen
              </Sidebar.Item>
              <Sidebar.Item icon={icons.key} data-force="focus">
                Schlüssel für Dienstkonten und Automatisierungen
              </Sidebar.Item>
            </Sidebar.Group>
          </Still>
        </div>
      </StateSection>
    </>
  );
}
