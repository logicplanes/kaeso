import { useState } from "react";
import { Avatar, InsetContent, KeyValue, List, Segmented, Select, SettingsGroup, SettingsRow, Skeleton, Switch, Text } from "@logicplanes/kaeso-ui";
import { keys } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Skeleton",
  description: "Holds the place of what is still loading, in its shape, so nothing moves when it comes.",
  group: "Messages",
  entry: "skeleton",
  import: "Skeleton",
  a11y: [
    "Screen readers never meet the shapes; the region around them says that it is busy.",
    "One that stands alone, such as a sheet's, says by itself that it is loading.",
    "With reduced motion it holds still.",
  ],
  instead: [
    { when: "The rows of a list or a table: it draws its own while it loads", use: "list" },
    { when: "Something somebody pressed is at work", use: "button" },
    { when: "Nobody can tell yet what will be there", use: "loader" },
    { when: "There is nothing to show, or it couldn't load", use: "empty" },
  ],
};
export const examples = [
  { id: "settings", title: "Until it is there", fn: "Settings", minHeight: 260 },
  { id: "sheet", title: "In a list and its details", fn: "Details", minHeight: 420 },
];
export const kinds = [
  { name: "A line", says: "of a text nobody knows yet", fn: "Line" },
  { name: "A known text", says: "as long as it will be, on as many lines", fn: "Known" },
  { name: "A word", says: "inside a sentence or a heading", fn: "Word" },
  { name: "Labels and values", says: "of a sheet or a panel", fn: "Fields" },
  { name: "A control", says: "for a field, a button or a switch", fn: "Control" },
  { name: "A picture", says: "of a person", fn: "Picture" },
  { name: "A plate", says: "for a chart or any other area", fn: "Plate", wide: true },
];
export const conditions = [
  { name: "Several lines", fn: "Lines" },
  { name: "Little room", fn: "Narrow" },
];
const ROWS = [
  { title: "Store content", hint: "Keeps the messages and replies of every request.", control: <Skeleton shape="control" className="h-20 w-36" /> },
  { title: "Keep requests for", hint: "Older ones are deleted for good.", control: <Skeleton shape="field" className="w-120" /> },
];
function View({ here, onChange }: { here: boolean; onChange: (here: boolean) => void }) {
  return (
    <Segmented
      aria-label="Shown"
      size="sm"
      value={here ? "loaded" : "loading"}
      onValueChange={(v) => onChange(v === "loaded")}
      options={[
        { value: "loading", label: "Loading" },
        { value: "loaded", label: "Loaded" },
      ]}
    />
  );
}
function Rows({ here = false }: { here?: boolean }) {
  return (
    <InsetContent>
      <SettingsGroup>
        {ROWS.map(({ title, hint, control }, i) => (
          <SettingsRow
            key={title}
            title={here ? title : <Skeleton text={title} />}
            description={here ? hint : <Skeleton text={hint} />}
            control={
              !here ? (
                control
              ) : i === 0 ? (
                <Switch aria-label={title} defaultChecked />
              ) : (
                <Select aria-label={title} size="sm" className="w-120" defaultValue="90" options={[{ value: "90", label: "90 days" }]} />
              )
            }
          />
        ))}
      </SettingsGroup>
    </InsetContent>
  );
}
export function Settings() {
  const [here, setHere] = useState(false);
  return (
    <div className="flex w-560 max-w-full flex-col items-center gap-24">
      <View here={here} onChange={setHere} />
      <div className="w-full" aria-busy={!here}>
        <Rows here={here} />
      </div>
    </div>
  );
}
export function Details() {
  const [here, setHere] = useState(false);
  return (
    <div className="flex w-full flex-col items-center gap-24">
      <View here={here} onChange={setHere} />
      <div className="grid w-full gap-32 md:grid-cols-2">
        <List aria-label="Keys" loading={!here} items={here ? keys.slice(0, 6).map(({ id, name }) => ({ id, title: name })) : []} />
        <div aria-busy={!here}>
          {here ? (
            <KeyValue
              items={[
                { label: "Key", value: keys[0]!.redacted, mono: true },
                { label: "Owner", value: "Ada Okafor" },
                { label: "Access", value: "Inference" },
                { label: "Expires", value: "1 Jan 2027" },
              ]}
            />
          ) : (
            <Skeleton shape="fields" lines={4} />
          )}
        </div>
      </div>
    </div>
  );
}
export function Line() {
  return <Skeleton shape="line" className="w-160" />;
}
export function Known() {
  return (
    <Text className="w-240">
      <Skeleton text="Requests to this model fail once it shuts down." />
    </Text>
  );
}
export function Word() {
  return (
    <Text>
      Spent <Skeleton shape="word" className="mx-4 w-64" /> this month
    </Text>
  );
}
export function Fields() {
  return <Skeleton shape="fields" lines={3} className="w-280 max-w-full" />;
}
export function Control() {
  return <Skeleton shape="control" className="w-160" />;
}
export function Picture() {
  return <Skeleton shape="circle" className="size-32" />;
}
export function Plate() {
  return <Skeleton className="h-120 w-full" />;
}
export function Lines() {
  return <Skeleton lines={3} className="w-280 max-w-full" />;
}
export function Narrow() {
  return (
    <div className="w-240 max-w-full">
      <Rows />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Shapes">
        <div className="flex w-560 max-w-full flex-wrap items-center gap-24">
          <Line />
          <Known />
          <Word />
          <Control />
          <Picture />
          <Skeleton className="h-80 w-160" />
          <Lines />
        </div>
      </StateSection>
      <StateSection title="Beside what it stands for">
        <div className="grid w-560 max-w-full grid-cols-2 items-center gap-24">
          <Rows />
          <Rows here />
          <Skeleton shape="circle" className="size-32" />
          <Avatar name="Ada Okafor" size={32} />
        </div>
      </StateSection>
      <StateSection title="Details, announced">
        <Skeleton shape="fields" announce className="w-400" />
      </StateSection>
      <StateSection title="In red, in grey, on ink">
        <div className="flex flex-col gap-16">
          <Text tone="danger">
            <Skeleton shape="word" className="w-160" />
          </Text>
          <Text tone="secondary">
            <Skeleton shape="word" className="w-160" />
          </Text>
          <div className="w-240 rounded-group bg-ink p-20 text-on-ink">
            <Skeleton lines={2} />
          </div>
        </div>
      </StateSection>
    </>
  );
}
