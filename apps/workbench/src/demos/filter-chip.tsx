import { useState } from "react";
import { Button, Empty, FilterChip, List, Menu, ProviderBadge, Select, Toolbar, icons, type FilterChipProps } from "@logicplanes/kaeso-ui";
import { keys, makeLogs } from "~/fixtures/kaeso";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "FilterChip",
  description: "A filter that is set over a list, read as one sentence: press it for another value, or take it away.",
  group: "Bars over a list",
  entry: "filter-chip",
  import: "FilterChip",
  keyboard: [
    ["Left Right", "In a toolbar, moves between the filters and their crosses"],
    ["Enter", "Opens the values"],
    ["Backspace Delete", "Takes the filter away; the focus goes on to the one beside it"],
  ],
  a11y: [
    "Its button reads as the whole sentence, “Status is 429”; the cross says which filter it takes away, “Remove the Status filter”.",
    "Each filter is a group named after what it filters by: “Filter: Status”.",
  ],
  instead: [
    { when: "Two to four filters that always stand in the bar", use: "select" },
    { when: "The list's own views, such as active and archived", use: "tabs" },
    { when: "Something on a thing itself, such as its labels", use: "tag" },
    { when: "The bar the filters stand in", use: "toolbar" },
  ],
};
export const examples = [{ id: "basic", title: "Request logs", fn: "Basic" }];
export const kinds = [
  { name: "One value", says: "chosen from what there is", fn: "One" },
  { name: "Several values", says: "counted, with how they compare", fn: "Several" },
  { name: "Text somebody types", says: "for what no list can hold", fn: "Typed" },
  { name: "On or off", says: "where its name says it all", fn: "Flag" },
];
export const conditions = [
  { name: "Nothing chosen yet", fn: "Unset" },
  { name: "Its values on their way", fn: "Loading" },
  { name: "Much too long", fn: "Long" },
];

const requests = makeLogs(80);
const PROPERTIES = {
  Status: { of: (r: (typeof requests)[number]) => String(r.status), values: ["200", "400", "429", "502"] },
  Model: { of: (r: (typeof requests)[number]) => r.model, values: [...new Set(requests.map((r) => r.model))].sort() },
  Key: { of: (r: (typeof requests)[number]) => r.key, values: [...new Set(requests.map((r) => r.key))].sort() },
};
type Property = keyof typeof PROPERTIES;
const ALL = Object.keys(PROPERTIES) as Property[];

export function Basic() {
  const [filters, setFilters] = useState<{ property: Property; value?: string }[]>([
    { property: "Status", value: "200" },
    { property: "Key", value: "checkout-web" },
  ]);
  const without = (property: Property) => filters.filter((f) => f.property !== property);
  const shown = requests.filter((r) => filters.every((f) => !f.value || PROPERTIES[f.property].of(r) === f.value));
  return (
    <div className="w-full">
      <Toolbar
        aria-label="Filter requests"
        filters={
          filters.length > 0 &&
          filters.map(({ property, value }) => (
            <FilterChip
              key={property}
              property={property}
              operator="is"
              value={value}
              values={PROPERTIES[property].values.map((v) => ({ value: v, label: v }))}
              selected={value ? [value] : []}
              defaultValuesOpen={!value}
              onSelectedChange={([v]) => setFilters(filters.map((f) => (f.property === property && v ? { property, value: v } : f)))}
              onRemove={() => setFilters(without(property))}
            />
          ))
        }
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
        <Menu>
          <Menu.Trigger>
            <Button variant="ghost" size="sm" leadingIcon={icons.add}>
              Add filter
            </Button>
          </Menu.Trigger>
          <Menu.Content>
            {ALL.map((property) => (
              <Menu.Item
                key={property}
                disabled={filters.some((f) => f.property === property)}
                onClick={() => setFilters([...without(property), { property }])}
              >
                {property}
              </Menu.Item>
            ))}
          </Menu.Content>
        </Menu>
      </Toolbar>
      <List
        aria-label="Requests"
        items={shown.slice(0, 3).map((r) => ({ id: r.id, title: r.model, subtitle: r.key, meta: `${r.status}` }))}
        empty={<Empty size="sm" title="No requests match these filters" />}
      />
    </div>
  );
}

export function One() {
  const [provider, setProvider] = useState("anthropic");
  const names: Record<string, string> = { anthropic: "Anthropic", google: "Google", openai: "OpenAI" };
  return (
    <FilterChip
      property="Provider"
      operator="is"
      value={names[provider]}
      values={Object.entries(names).map(([value, label]) => ({ value, label, leading: <ProviderBadge provider={value} size="sm" decorative /> }))}
      selected={[provider]}
      onSelectedChange={([v]) => v && setProvider(v)}
      onRemove={() => undefined}
    />
  );
}

export function Several() {
  const [operator, setOperator] = useState("is any of");
  const [chosen, setChosen] = useState(keys.slice(0, 2).map((k) => k.id));
  const first = keys.find((k) => k.id === chosen[0])?.name;
  return (
    <FilterChip
      property="Key"
      operator={operator}
      operators={["is any of", "is none of"]}
      onOperatorChange={setOperator}
      value={chosen.length > 1 ? `${chosen.length} keys` : first}
      multiple
      values={keys.map((k) => ({ value: k.id, label: k.name }))}
      selected={chosen}
      onSelectedChange={setChosen}
      onRemove={() => undefined}
    />
  );
}

export function Typed() {
  const [text, setText] = useState("rate limit");
  return (
    <FilterChip
      property="Message"
      operator="contains"
      value={text}
      freeText={(typed) => `Contains “${typed}”`}
      values={["Overloaded", "The app closed the connection"].map((v) => ({ value: v, label: v }))}
      selected={[text]}
      onSelectedChange={([v]) => v && setText(v)}
      onRemove={() => undefined}
    />
  );
}

export function Flag() {
  return <FilterChip property="Fell back" onRemove={() => undefined} />;
}

function Model(props: Partial<FilterChipProps>) {
  return (
    <FilterChip
      property="Model"
      operator="is"
      values={PROPERTIES.Model.values.map((v) => ({ value: v, label: v }))}
      onSelectedChange={() => undefined}
      onRemove={() => undefined}
      {...props}
    />
  );
}
export function Unset() {
  return <Model />;
}
export function Loading() {
  return <Model loading />;
}
export function Long() {
  return <Model value="claude-sonnet-5-6-20260929-with-extended-thinking" />;
}

export function States() {
  return (
    <>
      <Matrix
        title="Its sentence"
        rows={[{ label: "value" }]}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
        ]}
        render={(_, p) => <Model value="gpt-6.2-sol" {...p} />}
      />
      <Matrix
        title="Keyboard and open"
        rows={[{ label: "value" }]}
        columns={[
          { label: "Focus", props: { "data-force": "focus" } },
          { label: "Open", props: { "data-force": "open" } },
        ]}
        render={(_, p) => <Model value="gpt-6.2-sol" {...p} />}
      />
      <StateSection title="Kinds">
        <div className="flex w-400 max-w-full flex-wrap gap-8">
          <One />
          <Several />
          <Typed />
          <Flag />
          <FilterChip property="Slower than" value="5 s" values={[{ value: "5", label: "5 s" }]} onRemove={() => undefined} />
          <FilterChip property="Key" propertyIcon={icons.key} operator="is" value="checkout-web" onRemove={() => undefined} />
          <FilterChip property="Status" operator="is" value="429" />
        </div>
      </StateSection>
      <StateSection title="Not chosen, on its way, nothing to choose from">
        <div className="flex flex-wrap gap-8">
          <Unset />
          <Loading />
          <FilterChip property="Tag" operator="is" values={[]} onRemove={() => undefined} />
        </div>
      </StateSection>
      <StateSection title="Much too long, and much too narrow">
        <div className="flex flex-col items-start gap-12">
          <Long />
          <div className="w-160">
            <Long />
          </div>
        </div>
      </StateSection>
    </>
  );
}
