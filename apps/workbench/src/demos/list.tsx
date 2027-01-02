import { useState, type ReactNode } from "react";
import {
  List,
  Avatar,
  Badge,
  Button,
  Empty,
  Icon,
  InsetContent,
  Menu,
  Meter,
  PortalContainer,
  SelectionAction,
  Switch,
  icons,
  type ListGroup,
  type ListItemData,
} from "@logicplanes/kaeso-ui";
import { useFormatters } from "@logicplanes/kaeso-ui/i18n";
import { keys, members, models, NOW } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

function LastUsed({ at }: { at: string | Date }) {
  const { formatRelative } = useFormatters();
  return <>{formatRelative(at, NOW, { utc: true })}</>;
}

const keyRows: ListItemData[] = keys.map((k) => ({
  id: k.id,
  title: k.name,
  subtitle: <span className="mono text-small">{k.redacted}</span>,
  meta: <span className="text-small text-fg-secondary">{k.access === "platform" ? "Platform" : "Inference"}</span>,
  date: <LastUsed at={k.lastUsed} />,
}));
const groups: ListGroup[] = (["active", "disabled", "expired"] as const).map((state) => ({
  id: state,
  title: state[0]!.toUpperCase() + state.slice(1),
  onAdd: state === "active" ? () => undefined : undefined,
  addLabel: "Create key",
  items: keys
    .filter((k) => k.state === state)
    .map((k) => ({
      ...keyRows.find((row) => row.id === k.id)!,
      avatar: <Avatar name={k.owner} size={20} decorative />,
      actions: <Button variant="ghost" icon={icons.copy} aria-label="Copy key id" size="xs" />,
    })),
}));

export const meta = {
  title: "List",
  description: "Things people look through and act on, one to a row: keys, limits, members.",
  group: "Rows and tables",
  entry: "list",
  import: "List",
  keyboard: [
    ["Tab", "Enters the list on the last focused row, and the next Tab leaves it"],
    ["Up Down", "Moves between rows and group headers (also j k)"],
    ["Home End", "Moves to the first or the last row"],
    ["Space", "Selects or unselects the row (also x)"],
    ["Enter", "Opens the row; on a group header, collapses or expands the group"],
    ["Right Left", "Moves into the row's actions and back"],
    ["Escape", "Returns from an action to its row; on a row, clears the selection"],
    ["shift Up Down", "Extends the selection"],
    ["mod A", "Selects all"],
    ["mod Enter", "Left to the surrounding form, such as a dialog's submit"],
  ],
  a11y: [
    "An ARIA grid of one-cell rows with one tab stop: focus roves between rows and group headers, and checkboxes and row actions stay out of the tab order.",
    "Selection is aria-selected on the cell and only present when the list is selectable; disabled rows can be focused but not opened or selected.",
    "Row actions are reached with the right arrow and appear while their row has focus.",
    "While loading, the grid is aria-busy and shows rows shaped like items.",
    "Lists over 100 rows are virtualized.",
  ],
  instead: [
    { when: "Figures one compares column by column", use: "data-table" },
    { when: "Settings one changes in place", use: "settings-group" },
    { when: "The facts about one thing", use: "key-value" },
    { when: "One to pick in a form", use: "select" },
  ],
};
export const examples = [
  { id: "keys", title: "Keys by state", fn: "Keys" },
  { id: "limits", title: "Limits", fn: "Limits", description: "What a row has to say at its end can be more than words: here, how much of a limit is used." },
];
export const kinds = [
  { name: "With headings", says: "where the figures at the end don't explain themselves", fn: "WithHeadings", wide: true },
  { name: "Rows of two lines", says: "for people, servers and events", fn: "TwoLines", wide: true },
  { name: "Close rows", says: "in a sheet, for what belongs to one thing", fn: "Close", wide: true },
  { name: "Groups with a mark", says: "for things that belong to one place each, with one control for all of a place's", fn: "Marked", wide: true },
  { name: "In a card", says: "on a page of settings", fn: "InSettings", wide: true },
];
export const conditions = [
  { name: "Selecting", fn: "Selecting", wide: true },
  { name: "Off", fn: "Off", wide: true },
  { name: "Loading", fn: "Loading", wide: true },
  { name: "Empty", fn: "Nothing", wide: true },
  { name: "More to load", fn: "More", wide: true },
];

function Column({ width = "w-760", children }: { width?: string; children: ReactNode }) {
  return (
    <div className={`${width} bg-panel p-24`}>
      <InsetContent>{children}</InsetContent>
    </div>
  );
}
const invitations: ListItemData[] = [
  {
    id: "inv_1",
    title: "priya@northwind.example",
    subtitle: "Developer · invited by Ada Okafor",
    meta: <Badge>Pending</Badge>,
    actions: <Button size="sm">Resend</Button>,
  },
  {
    id: "inv_2",
    title: "sam@northwind.example",
    subtitle: "Viewer · invited by Lin Park",
    meta: <Badge>Pending</Badge>,
    actions: <Button size="sm">Resend</Button>,
  },
];
const memberRows: ListItemData[] = members.map((m) => ({
  id: m.id,
  title: m.name,
  subtitle: m.email,
  leading: <Avatar name={m.name} size={32} decorative />,
  meta: <Badge>{m.preset}</Badge>,
}));
export function InSettings() {
  return (
    <div className="w-full">
      <InsetContent>
        <List aria-label="Invitations" items={invitations} />
      </InsetContent>
    </div>
  );
}
const limits: ListGroup[] = [
  {
    id: "project",
    title: "Project",
    items: [
      {
        id: "l1",
        title: "Spend budget",
        subtitle: "Per month",
        glyph: <Icon icon={icons.budget} size="sm" />,
        meta: <Used value={0.64} says="$321.00 of $500.00" />,
      },
      { id: "l2", title: "Request rate", subtitle: "Per minute", glyph: <Icon icon={icons.limit} size="sm" />, meta: <Used value={0.09} says="54 of 600" /> },
    ],
  },
  {
    id: "keys",
    title: "Keys",
    items: [
      {
        id: "l3",
        title: "ci-runner",
        subtitle: "Tokens per day",
        glyph: <Icon icon={icons.limit} size="sm" />,
        meta: <Used value={0.86} says="430K of 500K" />,
      },
    ],
  },
];
function Used({ value, says }: { value: number; says: string }) {
  return (
    <span className="flex items-center gap-8 text-small text-fg-secondary tabular">
      {says}
      <Meter className="w-120" aria-label={says} value={value} />
    </span>
  );
}
export function Limits() {
  return (
    <div className="w-full">
      <List aria-label="Limits" stackOnPhone groups={limits} onOpen={() => undefined} />
    </div>
  );
}
export function WithHeadings() {
  return (
    <div className="w-full">
      <List
        aria-label="Models"
        headings={{ title: "Model", date: "Price per 1M", phone: "Price per 1M" }}
        onOpen={() => undefined}
        items={models.slice(0, 3).map((m) => ({
          id: m.id,
          title: m.name,
          subtitle: <span className="mono text-small">{m.model}</span>,
          date: `$${m.input} / $${m.output}`,
        }))}
      />
    </div>
  );
}
export function TwoLines() {
  return (
    <div className="w-full">
      <List aria-label="Members" density="comfortable" items={memberRows.slice(0, 3)} onOpen={() => undefined} />
    </div>
  );
}
export function Close() {
  return (
    <div className="w-full">
      <List aria-label="Keys of Ada Okafor" density="compact" items={keyRows.slice(0, 3)} />
    </div>
  );
}
const servers = [
  {
    id: "web",
    name: "Web search",
    state: "Connected",
    tools: [
      ["fetch_page", "Read a web page as clean Markdown", 34, true],
      ["search_web", "Search the web for any topic", 61, true],
    ],
  },
  {
    id: "tracker",
    name: "Issue tracker",
    state: "No sign-in",
    tools: [
      ["create_issue", "Create an issue in a team's backlog", 41, true],
      ["delete_issue", "Delete an issue with its comments and files", 0, false],
    ],
  },
] as const;
export function Marked() {
  const [on, setOn] = useState(new Set<string>(servers.flatMap((s) => s.tools.filter((t) => t[3]).map((t) => t[0]))));
  const turn = (names: readonly string[], to: boolean) => setOn((now) => new Set([...[...now].filter((n) => !names.includes(n)), ...(to ? names : [])]));
  return (
    <div className="w-full">
      <List
        aria-label="Tools"
        headings={{ title: "What it does", column: "Name", date: "Calls, 7 days", end: "On" }}
        columnWidth={120}
        onOpen={() => undefined}
        groups={servers.map((s) => {
          const names = s.tools.map((t) => t[0]);
          return {
            id: s.id,
            title: s.name,
            leading: <Avatar kind="org" name={s.name} size={24} decorative />,
            state: s.state,
            date: s.tools.reduce((sum, t) => sum + t[2], 0),
            end: (
              <span className="-me-8 flex shrink-0">
                <Menu>
                  <Menu.Trigger>
                    <Button variant="ghost" size="xs" trailingIcon={icons.chevronDown}>
                      {`${names.filter((n) => on.has(n)).length} of ${names.length} on`}
                    </Button>
                  </Menu.Trigger>
                  <Menu.Content align="end">
                    <Menu.Item onClick={() => turn(names, true)}>Turn all on</Menu.Item>
                    <Menu.Item onClick={() => turn(names, false)}>Turn all off</Menu.Item>
                  </Menu.Content>
                </Menu>
              </span>
            ),
            items: s.tools.map(([name, does, calls]) => ({
              id: name,
              title: does,
              badges: name === "delete_issue" && <Badge tone="warning">Destructive</Badge>,
              column: <span className="mono">{name}</span>,
              date: calls,
              end: <Switch size="sm" aria-label={`Offer ${name}`} checked={on.has(name)} onCheckedChange={(to) => turn([name], to)} />,
            })),
          };
        })}
      />
    </div>
  );
}
export function Selecting() {
  const [selected, setSelected] = useState(new Set([keyRows[1]!.id]));
  return (
    <div className="w-full">
      <List aria-label="Keys" items={keyRows.slice(0, 3)} selectable selected={selected} onSelectedChange={setSelected} selectionBar={false} />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-full">
      <List aria-label="Keys" items={keyRows.slice(0, 2).map((k, i) => ({ ...k, disabled: i === 1 }))} onOpen={() => undefined} />
    </div>
  );
}
export function Loading() {
  return (
    <div className="w-full">
      <List aria-label="Keys" items={[]} loading ghost={{ meta: 1 }} />
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-full">
      <List
        aria-label="Keys"
        items={[]}
        empty={
          <Empty
            icon={icons.key}
            title="No keys yet"
            description="Apps send a key with every request."
            actions={<Button leadingIcon={icons.add}>Create key</Button>}
          />
        }
      />
    </div>
  );
}
export function More() {
  const [n, setN] = useState(2);
  return (
    <div className="w-full">
      <List aria-label="Keys" items={keyRows.slice(0, n)} hasMore={n < keyRows.length} onLoadMore={() => setN((x) => x + 2)} />
    </div>
  );
}
export function Keys() {
  return (
    <div className="w-full">
      <List
        aria-label="Keys"
        groups={groups}
        onOpen={() => undefined}
        selectable
        selectionActions={
          <>
            <SelectionAction icon={icons.copy}>Copy ids</SelectionAction>
            <SelectionAction icon={icons.hide}>Disable</SelectionAction>
            <SelectionAction icon={icons.delete} danger>
              Delete
            </SelectionAction>
          </>
        }
      />
    </div>
  );
}
function Cell({ id, label, children }: { id: string; label: string; children: ReactNode }) {
  return (
    <div className="flex flex-col gap-4">
      <span className="text-caption font-medium text-fg-tertiary">{label}</span>
      <div data-cell={id}>{children}</div>
    </div>
  );
}

const one = groups[0]!.items.slice(0, 1);
const firstId = one[0]!.id;
const ROW_STATES: { id: string; label: string; force?: string; selected?: boolean; disabled?: boolean }[] = [
  { id: "rest", label: "Rest" },
  { id: "hover", label: "Hover", force: "hover" },
  { id: "pressed", label: "Pressed", force: "pressed" },
  { id: "focus", label: "Keyboard focus", force: "focus" },
  { id: "disabled", label: "Disabled", disabled: true },
];
const SELECTED_STATES = [
  { id: "rest", label: "Selected" },
  { id: "hover", label: "Selected, hover", force: "hover" },
  { id: "pressed", label: "Selected, pressed", force: "pressed" },
];

function RowStates({ prefix }: { prefix: string }) {
  return (
    <div className="flex w-560 flex-col gap-12">
      {ROW_STATES.map((s) => (
        <Cell key={s.id} id={`${prefix}-${s.id}`} label={s.label}>
          <List
            aria-label={s.label}
            items={s.disabled ? one.map((i) => ({ ...i, disabled: true })) : one}
            onOpen={() => undefined}
            selectable
            selectionBar={false}
            {...(s.force ? { "data-force-row": s.force } : {})}
          />
        </Cell>
      ))}
      {SELECTED_STATES.map((s) => (
        <Cell key={s.id} id={`${prefix}sel-${s.id}`} label={s.label}>
          <List
            aria-label={s.label}
            items={one}
            onOpen={() => undefined}
            selectable
            selectionBar={false}
            selected={new Set([firstId])}
            {...(s.force ? { "data-force-row": s.force } : {})}
          />
        </Cell>
      ))}
    </div>
  );
}

const many: ListItemData[] = Array.from({ length: 140 }, (_, i) => ({
  id: `req_${i}`,
  title: `checkout-web request ${i + 1}`,
  displayId: `req_01JB${String(1000 + i)}`,
  date: `${(i % 59) + 1} min ago`,
}));

export function States() {
  return (
    <>
      <StateSection title="Rows on the panel">
        <RowStates prefix="panel" />
      </StateSection>
      <StateSection title="Rows in a card">
        <div>
          <InsetContent>
            <RowStates prefix="card" />
          </InsetContent>
        </div>
      </StateSection>
      <StateSection title="Nothing there yet, in a card">
        <div className="w-560">
          <InsetContent>
            <List
              aria-label="Webhooks"
              items={[]}
              empty={<Empty title="No webhooks yet" description="Add one to post budget alerts, refused provider keys and more to a URL of yours." />}
            />
          </InsetContent>
        </div>
      </StateSection>
      <StateSection title="Secondary controls on a row's fill">
        <div className="flex w-560 flex-col gap-12">
          <List aria-label="Invitations hover" items={invitations} data-force-row="hover" />
          <List aria-label="Invitations selected" items={invitations} selectable selectionBar={false} selected={new Set(["inv_1"])} data-force-row="hover" />
          <InsetContent>
            <List aria-label="Invitations in a card" items={invitations} data-force-row="hover" />
          </InsetContent>
        </div>
      </StateSection>
      <StateSection title="Column headings over bare figures">
        <div className="w-640">
          <List
            aria-label="Models"
            headings={{ title: "Model", meta: "Price per 1M", date: "Released" }}
            items={[
              { id: "m_1", title: "Claude Haiku 5.5", meta: "$0.10 / $0.50", date: "Oct 2026" },
              { id: "m_2", title: "GPT-6.2 Sol", meta: "$2 / $10", date: "Sep 2026" },
            ]}
          />
        </div>
      </StateSection>
      <StateSection title="Selecting, with the floating bar">
        <div className="relative h-160 w-560 contain-layout">
          <PortalContainer>
            <List
              aria-label="Selecting"
              items={groups[0]!.items.slice(0, 2)}
              selectable
              selected={new Set([firstId])}
              selectionActions={
                <>
                  <SelectionAction icon={icons.copy}>Copy ids</SelectionAction>
                  <SelectionAction icon={icons.delete} danger>
                    Delete
                  </SelectionAction>
                </>
              }
            />
          </PortalContainer>
        </div>
      </StateSection>
      <StateSection title="Groups: collapsed, with an add button, in a selectable list, loading">
        <div className="flex w-560 flex-col gap-24">
          <List
            aria-label="Keys by state"
            selectable
            selectionBar={false}
            groups={[
              { ...groups[0]!, items: groups[0]!.items.slice(0, 2) },
              { ...groups[1]!, defaultCollapsed: true },
            ]}
          />
          <List aria-label="Loading keys" groups={groups.map((g) => ({ ...g, items: [] }))} loading />
        </div>
      </StateSection>
      <StateSection title="Compact, ids, a child row, a disabled row, a wrapping description">
        <div className="flex w-560 flex-col gap-24">
          <List
            aria-label="Aliases"
            density="compact"
            idWidth={120}
            items={[
              { id: "a", title: "checkout-default", displayId: "gpt-6-luna", children: [{ id: "b", title: "Fallback", displayId: "claude-haiku-5-5" }] },
              { id: "c", title: "support-triage", displayId: "claude-sonnet-5-6", disabled: true, date: "Paused" },
            ]}
          />
          <InsetContent>
            <List
              aria-label="Models"
              wrapSubtitle
              items={[
                {
                  id: "m",
                  title: "Claude Sonnet 5.6",
                  subtitle:
                    "Anthropic's balanced model for agents and coding. Supports tools, vision, PDFs and extended reasoning with up to 64,000 output tokens.",
                },
              ]}
            />
          </InsetContent>
        </div>
      </StateSection>
      <StateSection title="Comfortable: people, with a picture">
        <div className="w-560">
          <InsetContent>
            <List
              aria-label="Members"
              density="comfortable"
              items={[
                {
                  id: "mb_1",
                  title: "Ada Okafor",
                  subtitle: "ada@example.com",
                  leading: <Avatar name="Ada Okafor" size={32} decorative />,
                  meta: <Badge>Owner</Badge>,
                  date: "16 Jul 2026",
                },
                {
                  id: "mb_2",
                  title: "Lin Park",
                  subtitle: "lin@example.com",
                  leading: <Avatar name="Lin Park" size={32} decorative />,
                  meta: <Badge>Developer</Badge>,
                  date: "5 Aug 2026",
                },
              ]}
            />
          </InsetContent>
        </div>
      </StateSection>
      <StateSection title="In a card: a long badge gives way to the title">
        <Column>
          <List
            aria-label="Invitations, a long project"
            selectable
            selectionBar={false}
            wrapSubtitle
            items={[
              {
                id: "inv_long",
                title: "priya.raman@northwind.example",
                subtitle: "Invited by Ada Okafor · expires in 21 days",
                meta: (
                  <>
                    <Badge>Member</Badge>
                    <Badge shrink>Checkout assistant · Developer with production keys</Badge>
                  </>
                ),
                date: "Sent 12 Dec 2026",
              },
            ]}
          />
        </Column>
      </StateSection>
      <StateSection title="At phone width: lines, stacked rows, long titles">
        <div className="flex flex-col gap-24">
          <div className="w-360">
            <List aria-label="Keys, narrow" items={groups[0]!.items.slice(0, 3)} />
          </div>
          <Column width="w-360">
            <List
              aria-label="Members, narrow"
              items={[
                {
                  id: "a",
                  title: "Ada Okafor, platform and billing administrator",
                  subtitle: "ada.okafor@northwind-laboratories.example",
                  leading: <Avatar name="Ada Okafor" size={20} decorative />,
                  meta: <Badge>Owner</Badge>,
                },
                { id: "b", title: "checkout-assistant-production-worker", subtitle: "Service account · created by Lin Park", meta: <Badge>Developer</Badge> },
              ]}
            />
          </Column>
        </div>
      </StateSection>
      <StateSection title="Empty: in a card, and on the panel">
        <div className="flex w-560 flex-col gap-24">
          <InsetContent>
            <List
              aria-label="Invitations, none"
              items={[]}
              empty={<Empty size="md" title="No pending invitations" description="Accepted, revoked and expired invitations are under All." />}
            />
          </InsetContent>
          <List aria-label="Keys, none" items={[]} empty={<Empty size="compact" title="No keys match" description="Clear the search to see every key." />} />
        </div>
      </StateSection>
      <StateSection title="Over 100 rows: virtualized in its scroller">
        <div className="h-240 w-560 overflow-y-auto">
          <List aria-label="Requests" items={many} />
        </div>
      </StateSection>
    </>
  );
}
