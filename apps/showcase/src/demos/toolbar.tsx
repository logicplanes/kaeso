import { useState, type ReactNode } from "react";
import { Toolbar, Badge, Button, DisplayOptions, Empty, FilterChip, InsetContent, Input, List, Menu, Select, Tabs, icons } from "@logicplanes/kaeso-ui";
import { useLogDisplayOptions } from "~/fixtures/display-options";
import { makeLogs, members, projects } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Toolbar",
  description: "The bar over a list or a chart: what narrows it at the start, how it is sorted and shown at the end.",
  group: "Bars over a list",
  entry: "toolbar",
  import: "Toolbar",
  keyboard: [
    ["Tab", "Enters the bar on the control used last; a search, a Segmented and tabs are stops of their own"],
    ["Left Right", "Moves between controls, wrapping at the ends"],
  ],
  a11y: [
    "A toolbar with one tab stop for its buttons, selects and filters: arrows move between them.",
    "A field keeps its own tab stop, since its arrow keys move the caret: Tab leads from a filled search on to the filters.",
    "Tabs and the action stand outside the toolbar, which is named Filters unless it gets a name of its own; without controls there is no toolbar.",
  ],
  instead: [
    { when: "Actions on the whole page, beside its title", use: "page-header" },
    { when: "The views of a page, each with its own content", use: "tabs" },
    { when: "The heading of one part of a page and its action", use: "section" },
    { when: "One menu for how a list is shown", use: "display-options" },
  ],
};
export const examples = [{ id: "logs", title: "Request logs", fn: "Logs" }];
export const kinds = [
  { name: "Search and sort", says: "for a list people look through by name", fn: "Projects", wide: true },
  { name: "The list's own views", says: "with a search and what adds to the list", fn: "Members", wide: true },
  { name: "Filters one adds", says: "on a line of their own, where there are more than a bar can show", fn: "Requests", wide: true },
];
export const conditions = [
  { name: "Too narrow for one line", fn: "Narrow" },
  { name: "Nothing found", fn: "NothingFound" },
];

const requests = makeLogs(40);
const filterable: Record<string, { value: string; holds: (r: (typeof requests)[number]) => boolean }> = {
  Status: { value: "200", holds: (r) => r.status === 200 },
  Model: { value: "gpt-6.2-sol", holds: (r) => r.model === "gpt-6.2-sol" },
  Key: { value: "checkout-web", holds: (r) => r.key === "checkout-web" },
};

export function Logs() {
  const display = useLogDisplayOptions();
  const [filters, setFilters] = useState(["Status", "Model"]);
  const shown = requests.filter((r) => filters.every((f) => filterable[f]?.holds(r))).slice(0, 3);
  return (
    <div className="w-full">
      <Toolbar
        aria-label="Filter requests"
        end={<DisplayOptions {...display} />}
        filters={
          filters.length > 0 &&
          filters.map((f) => (
            <FilterChip key={f} property={f} operator="is" value={filterable[f]?.value} onRemove={() => setFilters(filters.filter((x) => x !== f))} />
          ))
        }
      >
        <Menu>
          <Menu.Trigger>
            <Button variant="ghost" size="sm" leadingIcon={icons.add}>
              Add filter
            </Button>
          </Menu.Trigger>
          <Menu.Content>
            {Object.keys(filterable).map((f) => (
              <Menu.Item key={f} disabled={filters.includes(f)} onClick={() => setFilters([...filters, f])}>
                {f}
              </Menu.Item>
            ))}
          </Menu.Content>
        </Menu>
      </Toolbar>
      <List aria-label="Requests" items={shown.map((r) => ({ id: r.id, title: r.model, subtitle: r.key, meta: `${r.status}` }))} />
    </div>
  );
}

export function Requests() {
  return (
    <div className="w-full">
      <Toolbar
        aria-label="Filter requests"
        end={<Input type="search" size="sm" aria-label="Request id" placeholder="Request id" className="w-160" />}
        filters={<FilterChip property="Status" operator="is" value="429" onRemove={() => undefined} />}
      >
        <Select
          aria-label="Time range"
          size="sm"
          icon={icons.calendar}
          defaultValue="24h"
          options={[
            { value: "24h", label: "Last 24 hours" },
            { value: "7d", label: "Last 7 days" },
          ]}
        />
        <Button variant="ghost" size="sm" leadingIcon={icons.add}>
          Add filter
        </Button>
      </Toolbar>
    </div>
  );
}

export function Projects({ query: initial = "" }: { query?: string }) {
  const [query, setQuery] = useState(initial);
  const [sort, setSort] = useState("name");
  const shown = projects
    .filter((p) => p.name.toLowerCase().includes(query.trim().toLowerCase()))
    .sort((a, b) => (sort === "keys" ? b.keys - a.keys : a.name.localeCompare(b.name)));
  return (
    <div className="w-full">
      <Toolbar
        aria-label="Filter projects"
        end={
          <Select
            aria-label="Sort"
            size="sm"
            icon={icons.sort}
            value={sort}
            onValueChange={(v) => setSort(String(v))}
            options={[
              { value: "name", label: "Name" },
              { value: "keys", label: "Most keys" },
            ]}
          />
        }
      >
        <Toolbar.Search aria-label="Search projects" placeholder="Project name" value={query} onValueChange={setQuery} />
      </Toolbar>
      <List
        aria-label="Projects"
        items={shown.map((p) => ({ id: p.id, title: p.name, meta: `${p.keys} keys` }))}
        empty={<Empty size="sm" title="No project by that name" />}
      />
    </div>
  );
}

export function NothingFound() {
  return <Projects query="billing" />;
}

function Column({ width = "w-full", children }: { width?: string; children: ReactNode }) {
  return (
    <div className={`${width} max-w-full`}>
      <InsetContent>{children}</InsetContent>
    </div>
  );
}

export function Members() {
  const [state, setState] = useState("all");
  const [query, setQuery] = useState("");
  const shown = members.slice(0, state === "invited" ? 1 : 3).filter((m) => m.name.toLowerCase().includes(query.trim().toLowerCase()));
  return (
    <Column>
      <Toolbar
        aria-label="Filter members"
        tabs={
          <Tabs variant="pill" value={state} onValueChange={(v) => setState(String(v))}>
            <Tabs.List aria-label="State">
              <Tabs.Tab value="all">All</Tabs.Tab>
              <Tabs.Tab value="invited">Invited</Tabs.Tab>
            </Tabs.List>
          </Tabs>
        }
        action={
          <Button size="sm" variant="primary" leadingIcon={icons.add}>
            Invite members
          </Button>
        }
      >
        <Toolbar.Search aria-label="Search members" placeholder="Name or email" value={query} onValueChange={setQuery} />
      </Toolbar>
      <List
        aria-label="Members"
        items={shown.map((m) => ({ id: m.id, title: m.name, subtitle: m.email, meta: <Badge>{m.preset}</Badge> }))}
        empty={<Empty size="sm" title="Nobody by that name" />}
      />
    </Column>
  );
}

export function Narrow() {
  return (
    <div className="w-400 max-w-full">
      <Logs />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateSection title="Room for one line">
        <div className="w-640">
          <Logs />
        </div>
      </StateSection>
      <StateSection title="Too narrow: the end stays on the first line, the filters on theirs">
        <Narrow />
      </StateSection>
      <StateSection title="In a settings column: tabs, a search and the action; tabs only; the action only">
        <div className="flex w-640 flex-col gap-24">
          <Members />
          <Column>
            <Toolbar
              tabs={
                <Tabs variant="pill" defaultValue="active">
                  <Tabs.List aria-label="State">
                    <Tabs.Tab value="active">Active</Tabs.Tab>
                    <Tabs.Tab value="archived">Archived</Tabs.Tab>
                  </Tabs.List>
                </Tabs>
              }
            />
          </Column>
          <Column>
            <Toolbar
              action={
                <Button size="sm" variant="primary" leadingIcon={icons.add}>
                  Create key
                </Button>
              }
            />
          </Column>
        </div>
      </StateSection>
      <StateSection title="Every kind of control on one line">
        <div className="w-800">
          <Requests />
        </div>
      </StateSection>
      <StateSection title="Nothing found">
        <div className="w-640">
          <NothingFound />
        </div>
      </StateSection>
    </>
  );
}
