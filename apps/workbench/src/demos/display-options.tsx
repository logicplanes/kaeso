import { useState } from "react";
import { Button, DataTable, DisplayOptions, List, ModelLabel, StatusCode, Toolbar, col, type ColumnDef } from "@logicplanes/kaeso-ui";
import { useLogDisplayOptions } from "~/fixtures/display-options";
import { NOW, makeLogs, providerNames, type LogRow } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "DisplayOptions",
  description: "How a list is shown, behind one button at the end of its bar: which columns, in what order, how dense.",
  group: "Bars over a list",
  entry: "display-options",
  import: "DisplayOptions",
  keyboard: [
    ["Enter Space", "Opens it from its button"],
    ["Tab", "Moves from one option to the next"],
    ["Space", "Ticks a column, or takes it away"],
    ["Escape", "Closes and returns focus"],
  ],
  a11y: [
    "The button is named “Display options”, and so is what it opens.",
    "The boxes are a group named by the words over them.",
    "A column that is ticked but has no room says so with its name; the line over the boxes counts them and names them all on a press or on focus.",
  ],
  instead: [
    { when: "What narrows a list, not how it looks", use: "filter-chip" },
    { when: "The order alone", use: "select" },
    { when: "The views of a page, each with its own content", use: "tabs" },
    { when: "Settings that hold for everybody, not for this list", use: "settings-group" },
  ],
};
export const examples = [
  { id: "requests", title: "Requests", fn: "Requests" },
  { id: "bar", title: "At the end of a toolbar", fn: "InABar" },
];

const requests = makeLogs(3);
const columns: Record<string, ColumnDef<LogRow, any>> = {
  Started: col.relative({ id: "Started", header: "Started", size: 104, priority: 3 }, (r) => r.time, { now: NOW }),
  Status: col.custom(
    { id: "Status", header: "Status", size: 88, priority: 1 },
    (r) => r.status,
    (v) => <StatusCode code={v} />,
  ),
  Model: col.custom(
    { id: "Model", header: "Model", size: 176, priority: 1, grow: true },
    (r) => r.model,
    (v, r) => <ModelLabel provider={r.provider} providerName={providerNames[r.provider]} model={v} />,
  ),
  Latency: col.duration({ id: "Latency", header: "Latency", size: 88, priority: 4 }, (r) => r.latencyMs),
  "First byte": col.duration({ id: "First byte", header: "First byte", size: 96, priority: 5 }, (r) => r.ttfbMs),
  Tokens: col.tokens({ id: "Tokens", header: "Tokens", size: 80, priority: 4 }, (r) => r.inputTokens + r.outputTokens),
  Cost: col.money({ id: "Cost", header: "Cost", size: 88, priority: 2 }, (r) => r.cost, { decimals: 4 }),
  Key: col.text({ id: "Key", header: "Key", size: 144, priority: 6 }, (r) => r.key),
};
const names = Object.keys(columns);
const options = names.map((name) => ({ value: name, label: name }));

function useDensity() {
  const [density, setDensity] = useState("default");
  const row = {
    label: "Density",
    value: density,
    onChange: setDensity,
    options: [
      { value: "default", label: "Comfortable" },
      { value: "compact", label: "Compact" },
    ],
  };
  return { density: density as "default" | "compact", row };
}

export function Requests() {
  const { density, row } = useDensity();
  const [shown, setShown] = useState(["Status", "Model", "Cost", "Key"]);
  const [hidden, setHidden] = useState<string[]>([]);
  return (
    <div className="flex w-full flex-col items-center gap-24">
      <DisplayOptions inline rows={[row]} properties={{ label: "Columns", options, value: shown, onChange: setShown, hidden }} />
      <div className="w-full">
        <DataTable
          aria-label="Requests"
          data={requests}
          columns={names.filter((name) => shown.includes(name)).map((name) => columns[name]!)}
          getRowId={(r) => r.id}
          density={density}
          onHiddenColumnsChange={setHidden}
        />
      </div>
    </div>
  );
}
export function InABar() {
  const { density, row } = useDensity();
  return (
    <div className="w-full">
      <Toolbar aria-label="Filter requests" end={<DisplayOptions rows={[row]} />}>
        <Toolbar.Search aria-label="Search requests" placeholder="Search" />
      </Toolbar>
      <List aria-label="Requests" density={density} items={requests.map((r) => ({ id: r.id, title: r.model, meta: `${r.status}` }))} />
    </div>
  );
}

export const kinds = [
  { name: "A few choices", says: "for a list that always shows the same", fn: "Choices" },
  { name: "Columns", says: "for a table with more of them than one needs at a time", fn: "Columns" },
  { name: "With a view", says: "where the same things can stand as a list or on a board", fn: "Board", wide: true },
];
export const conditions = [
  { name: "Columns without room", fn: "NoRoom" },
  { name: "Changed, with a way back", fn: "Changed" },
];
export function Choices() {
  const { rows, toggles } = useLogDisplayOptions();
  return <DisplayOptions inline rows={rows} toggles={toggles} />;
}
function Shown({ start, hidden, way = false }: { start: string[]; hidden?: string[]; way?: boolean }) {
  const [value, setValue] = useState(start);
  return (
    <DisplayOptions
      inline
      properties={{ label: "Columns", options, value, onChange: setValue, hidden }}
      footer={
        way && (
          <Button size="sm" onClick={() => setValue(names.slice(0, 4))}>
            Reset
          </Button>
        )
      }
    />
  );
}
export function Columns() {
  return <Shown start={names.slice(0, 5)} />;
}
export function Board() {
  const { view, rows, properties } = useLogDisplayOptions();
  return <DisplayOptions inline view={view} rows={rows} properties={properties} />;
}
export function NoRoom() {
  return <Shown start={names.slice(0, 7)} hidden={["First byte", "Tokens"]} />;
}
export function Changed() {
  return <Shown start={["Status", "Model", "Key"]} way />;
}

const LONG = ["Zeit bis zum ersten Byte", "Vorgangsbeschreibungskennung", "Anbieter-Anfrage", "Kosten"].map((label) => ({ value: label, label }));
export function States() {
  const all = useLogDisplayOptions();
  const { row } = useDensity();
  const [long, setLong] = useState(["Kosten", "Zeit bis zum ersten Byte"]);
  return (
    <>
      <StateSection title="Everything">
        <DisplayOptions inline {...all} rows={[...all.rows, row]} />
      </StateSection>
      <StateSection title="Toggles only">
        <DisplayOptions inline toggles={all.toggles} />
      </StateSection>
      <StateSection title="Without room, and with a way back">
        <div className="flex flex-col gap-16">
          <NoRoom />
          <Changed />
        </div>
      </StateSection>
      <StateSection title="Much too long">
        <DisplayOptions
          inline
          rows={[{ label: "Darstellungsdichte der Anfragenliste", value: "a", onChange: () => undefined, options: LONG.slice(0, 2) }]}
          properties={{ label: "Angezeigte Eigenschaften", options: LONG, value: long, onChange: setLong, hidden: ["Zeit bis zum ersten Byte"] }}
        />
      </StateSection>
    </>
  );
}
