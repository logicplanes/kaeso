import { useEffect, useRef, useState } from "react";
import { AppFrame, Button, KeyValue, List, PageHeader, StatusCode, Tabs, InsetContent, icons } from "@logicplanes/kaeso-ui";
import { members, models } from "~/fixtures/kaeso";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "Tabs",
  description: "Leads between the views of a page, or between the parts of one thing such as a request or a member list.",
  group: "Choosing one or some",
  entry: "tabs",
  import: "Tabs",
  keyboard: [
    ["Left Right", "Moves focus between tabs"],
    ["Home End", "Moves focus to the first or last tab"],
    ["Enter Space", "Opens the focused tab"],
  ],
  a11y: [
    "role=tablist with tabs and panels wired by Base UI; arrows move focus and Enter or Space opens the tab, so a slow panel never loads on the way past.",
    "A row that is cut scrolls until the chosen tab is clear of the fade, with a piece of the next one beside it.",
    "In forced colours the chosen tab has a thin outline or its line, and the focus a thick one.",
  ],
  instead: [
    { when: "The same thing shown another way: 7 or 30 days, a list or a board", use: "segmented" },
    { when: "Pages of their own, each with its place in the navigation", use: "sidebar" },
    { when: "More than about seven, or a filter with many values", use: "select" },
  ],
};
export const examples = [
  { id: "request", title: "A request", fn: "Request" },
  { id: "nested", title: "A list with views of its own", fn: "Nested" },
  { id: "header", title: "In a page's header", fn: "InAHeader" },
];
export function Request() {
  return (
    <Tabs defaultValue="overview" className="w-480 max-w-full">
      <Tabs.List aria-label="Request">
        <Tabs.Tab value="overview">Overview</Tabs.Tab>
        <Tabs.Tab value="request">Request</Tabs.Tab>
        <Tabs.Tab value="reply">Reply</Tabs.Tab>
      </Tabs.List>
      <Tabs.Panel value="overview" className="pt-16">
        <KeyValue
          items={[
            { label: "Status", value: <StatusCode code={200} showText /> },
            { label: "Model", value: "claude-sonnet-5-6", mono: true },
            { label: "Duration", value: "1.84 s" },
          ]}
        />
      </Tabs.Panel>
      <Tabs.Panel value="request" className="pt-16">
        <KeyValue
          items={[
            { label: "User", value: "Where is my order?", wrap: true },
            { label: "Input", value: "412 tokens" },
            { label: "Sent by", value: "checkout-web" },
          ]}
        />
      </Tabs.Panel>
      <Tabs.Panel value="reply" className="pt-16">
        <KeyValue
          items={[
            { label: "Assistant", value: "It left the warehouse this morning.", wrap: true },
            { label: "Output", value: "38 tokens" },
            { label: "Finished", value: "Stop" },
          ]}
        />
      </Tabs.Panel>
    </Tabs>
  );
}
const aliases = [
  { id: "fast", title: "fast", subtitle: "GPT-6 Luna" },
  { id: "careful", title: "careful", subtitle: "Claude Sonnet 5.6" },
];
export function InAHeader() {
  const [view, setView] = useState("catalogue");
  const catalogue = models.slice(0, 3).map((m) => ({ id: m.id, title: m.name, subtitle: m.model }));
  return (
    <div className="flex h-240 w-full flex-col bg-panel">
      <PageHeader
        title="Models"
        tabs={
          <Tabs variant="pill" value={view} onValueChange={setView}>
            <Tabs.List aria-label="Models">
              <Tabs.Tab value="catalogue" count={catalogue.length}>
                Catalogue
              </Tabs.Tab>
              <Tabs.Tab value="aliases" count={aliases.length}>
                Aliases
              </Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        actions={
          <Button size="sm" variant="primary" leadingIcon={icons.add}>
            Add model
          </Button>
        }
      />
      <AppFrame.Body padding="list">
        <List aria-label={view === "catalogue" ? "Catalogue" : "Aliases"} items={view === "catalogue" ? catalogue : aliases} />
      </AppFrame.Body>
    </div>
  );
}
const invites = [
  { id: "mira", title: "mira@northwind.example", subtitle: "Expires in 6 days" },
  { id: "jon", title: "jon@northwind.example", subtitle: "Accepted" },
];
export function Nested() {
  const [shown, setShown] = useState("pending");
  return (
    <Tabs defaultValue="invites" className="w-480 max-w-full">
      <Tabs.List aria-label="People">
        <Tabs.Tab value="members">Members</Tabs.Tab>
        <Tabs.Tab value="invites">Invites</Tabs.Tab>
      </Tabs.List>
      <Tabs.Panel value="members" className="pt-16">
        <InsetContent>
          <List aria-label="Members" items={members.slice(0, 3).map((m) => ({ id: m.id, title: m.name, subtitle: m.email }))} />
        </InsetContent>
      </Tabs.Panel>
      <Tabs.Panel value="invites" className="flex flex-col gap-16 pt-16">
        <Tabs variant="pill" value={shown} onValueChange={setShown}>
          <Tabs.List aria-label="Invites">
            <Tabs.Tab value="pending">Pending</Tabs.Tab>
            <Tabs.Tab value="all">All</Tabs.Tab>
          </Tabs.List>
        </Tabs>
        <InsetContent>
          <List aria-label="Invites" items={shown === "pending" ? invites.slice(0, 1) : invites} />
        </InsetContent>
      </Tabs.Panel>
    </Tabs>
  );
}
export const kinds = [
  { name: "Filled", says: "for the views of a page or of its list", fn: "Pills" },
  { name: "Underlined", says: "for the parts of one thing, over their content", fn: "Underlined" },
  { name: "With a number", says: "where a tab opens a list of its own; a filter of the same list has none", fn: "Counted" },
];
export const conditions = [
  { name: "Off, with its reason", fn: "Off" },
  { name: "Too narrow: the row scrolls", fn: "Narrow" },
];
export function Pills() {
  return (
    <Tabs variant="pill" defaultValue="active">
      <Tabs.List aria-label="Keys">
        <Tabs.Tab value="active">Active</Tabs.Tab>
        <Tabs.Tab value="archived">Archived</Tabs.Tab>
        <Tabs.Tab value="all">All</Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}
export function Underlined() {
  return (
    <Tabs defaultValue="settings">
      <Tabs.List aria-label="Logging">
        <Tabs.Tab value="settings">Settings</Tabs.Tab>
        <Tabs.Tab value="storage">Storage</Tabs.Tab>
        <Tabs.Tab value="deletions">Deletions</Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}
export function Counted() {
  return (
    <Tabs variant="pill" defaultValue="tools">
      <Tabs.List aria-label="Tools">
        <Tabs.Tab value="tools" count={1204}>
          Tools
        </Tabs.Tab>
        <Tabs.Tab value="servers" count={12}>
          Servers
        </Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}
export function Off() {
  return (
    <Tabs defaultValue="settings">
      <Tabs.List aria-label="Logging">
        <Tabs.Tab value="settings">Settings</Tabs.Tab>
        <Tabs.Tab value="storage" disabled disabledReason="Only an admin sees the storage.">
          Storage
        </Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}
export function Narrow() {
  return (
    <Tabs variant="pill" defaultValue="cost" className="w-280">
      <Tabs.List aria-label="Analytics">
        <Tabs.Tab value="overview">Overview</Tabs.Tab>
        <Tabs.Tab value="cost">Cost</Tabs.Tab>
        <Tabs.Tab value="models">Models</Tabs.Tab>
        <Tabs.Tab value="members">Members</Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}
type Force = "hover" | "pressed" | "focus" | undefined;

function OnePill({
  label,
  selected,
  force,
  disabled,
  count,
}: {
  label: string;
  selected?: boolean;
  force?: Force;
  disabled?: boolean | undefined;
  count?: number;
}) {
  return (
    <Tabs variant="pill" value={selected ? "t" : "other"}>
      <Tabs.List aria-label={label}>
        <Tabs.Tab value="t" {...(force ? { "data-force": force } : {})} {...(disabled ? { disabled } : {})} {...(count !== undefined ? { count } : {})}>
          {label}
        </Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}

function OneUnderline({ label, selected, force, disabled }: { label: string; selected?: boolean; force?: Force; disabled?: boolean | undefined }) {
  return (
    <Tabs value={selected ? "t" : "other"}>
      <Tabs.List aria-label={label}>
        <Tabs.Tab value="t" {...(force ? { "data-force": force } : {})} {...(disabled ? { disabled } : {})}>
          {label}
        </Tabs.Tab>
      </Tabs.List>
    </Tabs>
  );
}

const COLUMNS = ["Rest", "Hover", "Pressed", "Focus", "Disabled"];
const FORCES: { id: string; force?: Force; disabled?: boolean }[] = [
  { id: "rest" },
  { id: "hover", force: "hover" },
  { id: "pressed", force: "pressed" },
  { id: "focus", force: "focus" },
  { id: "disabled", disabled: true },
];

export function States() {
  return (
    <>
      <StateMatrix title="Pill tabs" columns={COLUMNS}>
        <StateRow label="Not selected">
          {FORCES.map((f) => (
            <StateCell key={f.id} id={`pill-${f.id}`}>
              <OnePill label="Active" force={f.force} disabled={f.disabled} />
            </StateCell>
          ))}
        </StateRow>
        <StateRow label="Selected">
          {FORCES.map((f) => (
            <StateCell key={f.id} id={`pill-sel-${f.id}`}>
              <OnePill label="Active" selected force={f.force} disabled={f.disabled} />
            </StateCell>
          ))}
        </StateRow>
        <StateRow label="With count">
          <StateCell id="pill-count-rest">
            <OnePill label="All" count={6} />
          </StateCell>
          <StateCell id="pill-count-selected">
            <OnePill label="All" selected count={6} />
          </StateCell>
        </StateRow>
      </StateMatrix>
      <StateMatrix title="Underline tabs" columns={COLUMNS}>
        <StateRow label="Not selected">
          {FORCES.map((f) => (
            <StateCell key={f.id} id={`line-${f.id}`}>
              <OneUnderline label="Request" force={f.force} disabled={f.disabled} />
            </StateCell>
          ))}
        </StateRow>
        <StateRow label="Selected">
          {FORCES.map((f) => (
            <StateCell key={f.id} id={`line-sel-${f.id}`}>
              <OneUnderline label="Request" selected force={f.force} disabled={f.disabled} />
            </StateCell>
          ))}
        </StateRow>
      </StateMatrix>
      <StateSection title="Pill tabs in a settings column: the first pill on the title's edge">
        <div className="w-full max-w-480 bg-panel">
          <h2 className="mb-16 text-title-lg font-semibold text-fg">Keys</h2>
          <InsetContent>
            <Tabs variant="pill" defaultValue="all">
              <Tabs.List aria-label="Keys">
                <Tabs.Tab value="all" count={6}>
                  All
                </Tabs.Tab>
                <Tabs.Tab value="active" count={3}>
                  Active
                </Tabs.Tab>
                <Tabs.Tab value="disabled">Disabled</Tabs.Tab>
                <Tabs.Tab value="archived" icon={icons.stack}>
                  Archived
                </Tabs.Tab>
              </Tabs.List>
            </Tabs>
          </InsetContent>
        </div>
      </StateSection>
      <StateSection title="Underline tabs with icons, counts and a long label">
        <Tabs defaultValue="overview" className="w-full max-w-560">
          <Tabs.List aria-label="Request">
            <Tabs.Tab value="overview" icon={icons.stack}>
              Overview
            </Tabs.Tab>
            <Tabs.Tab value="logs" count={128}>
              Logs
            </Tabs.Tab>
            <Tabs.Tab value="latency">Antwortzeiten und Durchsatz</Tabs.Tab>
          </Tabs.List>
          <Tabs.Panel value="overview" data-force="focus" className="mt-8 rounded-item p-12 text-body text-fg-secondary">
            Panel focus: the gateway answered in 1.2 s.
          </Tabs.Panel>
        </Tabs>
      </StateSection>
      <StateSection title="Overflowing at 280px: scrolled to the middle, both edges fade">
        <Scrolled />
      </StateSection>
    </>
  );
}

function Scrolled() {
  const list = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (list.current) list.current.scrollLeft = 96;
  }, []);
  return (
    <div className="w-280">
      <Tabs defaultValue="response">
        <Tabs.List ref={list} aria-label="Request">
          <Tabs.Tab value="overview">Overview</Tabs.Tab>
          <Tabs.Tab value="conversation">Conversation</Tabs.Tab>
          <Tabs.Tab value="request">Request</Tabs.Tab>
          <Tabs.Tab value="response">Response</Tabs.Tab>
          <Tabs.Tab value="archive">Archive</Tabs.Tab>
        </Tabs.List>
      </Tabs>
    </div>
  );
}
