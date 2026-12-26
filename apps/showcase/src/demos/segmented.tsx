import { useState } from "react";
import { Input, List, Segmented, Toolbar, icons } from "@logicplanes/kaeso-ui";
import { keys, members } from "~/fixtures/kaeso";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Segmented",
  description: "One choice out of a few that are all worth seeing: the period of a chart, a list or a board.",
  group: "Choosing one or some",
  entry: "segmented",
  import: "Segmented",
  keyboard: [["Left Right", "Moves and selects"]],
  a11y: ["A radio group: one stop in the tab order, arrows choose.", "Icon-only options need an aria-label, shown as a tooltip."],
  instead: [
    { when: "More than five choices, or no room for all of them", use: "select" },
    { when: "The views of a page, each with its own content", use: "tabs" },
    { when: "Something that is on or off", use: "switch" },
    { when: "Choices that need a sentence each", use: "radio" },
  ],
};
export const examples = [
  { id: "period", title: "Period", fn: "Period" },
  { id: "bar", title: "In a toolbar", fn: "InABar" },
];
export function Period() {
  return (
    <Segmented
      aria-label="Period"
      defaultValue="7d"
      options={[
        { value: "24h", label: "24h" },
        { value: "7d", label: "7d" },
        { value: "30d", label: "30d" },
        { value: "90d", label: "90d" },
      ]}
    />
  );
}
export function InABar() {
  const [shown, setShown] = useState("members");
  const rows = (shown === "members" ? members : keys).slice(0, 3).map(({ id, name }) => ({ id, title: name }));
  return (
    <div className="w-full">
      <Toolbar aria-label="Access">
        <Segmented
          aria-label="Shown"
          size="sm"
          value={shown}
          onValueChange={setShown}
          options={[
            { value: "members", label: "Members" },
            { value: "keys", label: "Keys" },
          ]}
        />
        <Toolbar.Spacer />
        <div className="order-last basis-full sm:order-none sm:w-160 sm:basis-auto">
          <Input type="search" size="sm" aria-label="Search" placeholder="Search" />
        </div>
      </Toolbar>
      <List aria-label={shown === "members" ? "Members" : "Keys"} items={rows} />
    </div>
  );
}
export function View() {
  return (
    <Segmented
      aria-label="View"
      size="sm"
      defaultValue="list"
      options={[
        { value: "list", label: "List", icon: icons.list },
        { value: "board", label: "Board", icon: icons.board },
      ]}
    />
  );
}
export const kinds = [
  { name: "Words", says: "for a few short choices", fn: "Period" },
  { name: "Words with icons", says: "where a picture is quicker than the word", fn: "View" },
  { name: "Icons alone", says: "in a bar without room; each has its name as a tooltip", fn: "Icons" },
  { name: "Full width", says: "as a field of a form", fn: "Wide", wide: true },
];
export const conditions = [
  { name: "Chosen", fn: "Period" },
  { name: "One choice off", fn: "OneOff" },
  { name: "Off", fn: "Off" },
];
export function Icons() {
  return (
    <Segmented
      aria-label="View"
      size="sm"
      defaultValue="list"
      options={[
        { value: "list", icon: icons.list, "aria-label": "List" },
        { value: "board", icon: icons.board, "aria-label": "Board" },
      ]}
    />
  );
}
export function Wide() {
  return (
    <div className="w-400 max-w-full">
      <Segmented
        aria-label="Applies to"
        fullWidth
        defaultValue="project"
        options={[
          { value: "project", label: "Project" },
          { value: "member", label: "Member" },
          { value: "key", label: "Key" },
        ]}
      />
    </div>
  );
}
export function OneOff() {
  return <Segmented aria-label="Period" defaultValue="7d" options={[...period, { value: "90d", label: "90d", disabled: true }]} />;
}
export function Off() {
  return <Segmented aria-label="Period" disabled defaultValue="7d" options={period} />;
}
const period = [
  { value: "7d", label: "7d" },
  { value: "30d", label: "30d" },
];

function PeriodWith({ target, props }: { target: string; props: Record<string, unknown> }) {
  const { disabled, ...force } = props as { disabled?: boolean; "data-force"?: string };
  return (
    <Segmented
      aria-label="Period"
      size="sm"
      defaultValue="7d"
      options={period.map((o) => (o.value === target ? { ...o, ...force, ...(disabled ? { disabled } : {}) } : o))}
    />
  );
}

export function States() {
  return (
    <>
      <Matrix
        title="Options"
        rows={[{ label: "unselected" }]}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
        ]}
        render={(_, p) => <PeriodWith target="30d" props={p} />}
      />
      <Matrix
        title="Keyboard and off"
        rows={[{ label: "unselected" }]}
        columns={[
          { label: "Focus", props: { "data-force": "focus" } },
          { label: "Disabled", props: { disabled: true } },
        ]}
        render={(_, p) => <PeriodWith target="30d" props={p} />}
      />
      <Matrix
        title="Selected option"
        rows={[{ label: "selected" }]}
        columns={[
          { label: "Rest", props: {} },
          { label: "Focus", props: { "data-force": "focus" } },
          { label: "Disabled", props: { disabled: true } },
        ]}
        render={(_, p) => <PeriodWith target="7d" props={p} />}
      />
      <StateSection title="Sizes and content">
        <div className="flex flex-col items-start gap-16">
          <Period />
          <View />
          <Segmented
            aria-label="Icons only"
            size="sm"
            defaultValue="list"
            options={[
              { value: "list", icon: icons.list, "aria-label": "List" },
              { value: "board", icon: icons.board, "aria-label": "Board" },
            ]}
          />
          <Segmented
            aria-label="Disabled"
            disabled
            defaultValue="a"
            options={[
              { value: "a", label: "OpenAI" },
              { value: "b", label: "Anthropic" },
            ]}
          />
          <Segmented
            aria-label="Retention"
            defaultValue="30"
            options={[
              { value: "7", label: "7 Tage" },
              { value: "30", label: "30 Tage" },
              { value: "unlimited", label: "Unbegrenzt aufbewahren" },
            ]}
          />
          <div className="w-400">
            <Segmented
              aria-label="Full width"
              fullWidth
              defaultValue="a"
              options={[
                { value: "a", label: "Responses" },
                { value: "b", label: "Chat Completions" },
              ]}
            />
          </div>
        </div>
      </StateSection>
    </>
  );
}
