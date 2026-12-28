import { useState } from "react";
import { KeyValue, Tag, icons } from "@logicplanes/kaeso-ui";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Tag",
  description: "A small thing one can press, switch on and off or take away: a column to show, a request's tag, an address, a file.",
  group: "Small marks",
  entry: "tag",
  import: "Tag",
  keyboard: [["Enter Space", "Presses it, or takes it away on its cross"]],
  a11y: [
    "One that can be pressed is a button, and what is on or off says so.",
    "The cross is a button of its own, named after what it takes away. A finger that meant the name never hits it.",
  ],
  instead: [
    { when: "A word that says what kind something is", use: "badge" },
    { when: "Several things typed into a field", use: "tag-input" },
    { when: "Several things chosen from a list", use: "combobox" },
    { when: "One choice out of a few", use: "segmented" },
    { when: "A condition that narrows a list", use: "filter-chip" },
  ],
};
export const examples = [
  { id: "columns", title: "Columns to show", fn: "Columns" },
  { id: "request", title: "On a request", fn: "OnARequest", description: "The tags an app sent with it: pressing one shows the requests that have it too." },
];
export const kinds = [
  { name: "On or off", says: "where several can be on at once", fn: "OnOrOff" },
  { name: "To press", says: "where it leads to more of the same", fn: "ToPress" },
  { name: "With a cross", says: "for what one added and can take away", fn: "WithACross" },
  { name: "Only there", says: "for a thing nobody can change here, such as a file that was sent", fn: "OnlyThere" },
  { name: "Small", says: "in a row, or where there are many", fn: "Small" },
];
export const conditions = [
  { name: "Not accepted, with the reason", fn: "NotAccepted" },
  { name: "Too long for its place", fn: "TooLong" },
];
const COLUMNS = ["Started", "Status", "Model", "Provider", "Duration", "Tokens", "Cost", "Key", "Request id", "Client", "Feedback"];
const none = () => undefined;

function Toggles({ of, chosen }: { of: string[]; chosen: string[] }) {
  const [on, setOn] = useState(chosen);
  return (
    <div className="flex flex-wrap gap-6 coarse:gap-y-12">
      {of.map((p) => (
        <Tag key={p} size="sm" pressed={on.includes(p)} onClick={() => setOn((x) => (x.includes(p) ? x.filter((y) => y !== p) : [...x, p]))}>
          {p}
        </Tag>
      ))}
    </div>
  );
}
export function Columns() {
  return <Toggles of={COLUMNS} chosen={COLUMNS.slice(0, 7)} />;
}
export function OnARequest() {
  return (
    <div className="w-full">
      <KeyValue
        items={[
          { label: "Key", value: "checkout-web" },
          {
            label: "Tags",
            value: (
              <span className="flex flex-wrap gap-4 coarse:gap-y-12">
                {["checkout", "team:payments", "release-42"].map((tag) => (
                  <Tag key={tag} size="sm" onClick={none} aria-label={`Show only requests tagged ${tag}`}>
                    {tag}
                  </Tag>
                ))}
              </span>
            ),
          },
        ]}
      />
    </div>
  );
}
export function OnOrOff() {
  return <Toggles of={["Cost", "Key"]} chosen={["Cost"]} />;
}
export function ToPress() {
  return <Tag onClick={none}>team:payments</Tag>;
}
export function WithACross() {
  return <Tag onRemove={none}>lin@example.com</Tag>;
}
export function OnlyThere() {
  return <Tag icon={icons.pdf}>invoice.pdf</Tag>;
}
export function Small() {
  return (
    <Tag size="sm" onClick={none}>
      checkout
    </Tag>
  );
}
export function NotAccepted() {
  return (
    <Tag invalid hint="Not an email address" onRemove={none}>
      lin@example
    </Tag>
  );
}
export function TooLong() {
  return (
    <div className="flex w-200">
      <Tag onRemove={none}>checkout-assistant-production-worker</Tag>
    </div>
  );
}
const PRESS_COLUMNS = [
  { label: "Rest", props: {} },
  { label: "Hover", props: { "data-force": "hover" } },
  { label: "Pressed", props: { "data-force": "pressed" } },
  { label: "Focus", props: { "data-force": "focus" } },
  { label: "Not accepted", props: { invalid: true } },
];

export function States() {
  return (
    <>
      <Matrix
        title="To press"
        rows={[{ label: "md" }, { label: "sm" }]}
        columns={PRESS_COLUMNS}
        render={(r, p) => (
          <Tag size={r.label as "md"} onClick={none} {...p}>
            team:payments
          </Tag>
        )}
      />
      <Matrix
        title="On or off"
        rows={[
          { label: "off", pressed: false },
          { label: "on", pressed: true },
        ]}
        columns={PRESS_COLUMNS}
        render={(r, p) => (
          <Tag size="sm" pressed={r.pressed} onClick={none} {...p}>
            Duration
          </Tag>
        )}
      />
      <Matrix
        title="Pressed and taken away"
        rows={[{ label: "both" }]}
        columns={PRESS_COLUMNS.slice(0, 3)}
        render={(_r, p) => (
          <Tag icon={icons.key} onClick={none} onRemove={none} {...p}>
            checkout-web
          </Tag>
        )}
      />
      <StateSection title="With a cross, only there, small, not accepted, too long">
        <div className="flex w-480 flex-col gap-12">
          <div className="flex flex-wrap items-center gap-6">
            <WithACross />
            <OnlyThere />
            <Tag icon={icons.audio}>voicemail.mp3</Tag>
            <Tag size="sm">checkout</Tag>
            <Tag size="sm" onRemove={none}>
              checkout
            </Tag>
            <NotAccepted />
          </div>
          <div className="flex w-200 flex-col items-start gap-6">
            <Tag>checkout-assistant-production-worker</Tag>
            <Tag onClick={none}>checkout-assistant-production-worker</Tag>
            <Tag onRemove={none}>checkout-assistant-production-worker</Tag>
          </div>
        </div>
      </StateSection>
      <StateSection title="On a hovered row, a chosen row and a card">
        <div className="flex w-480 flex-col gap-8">
          {["bg-panel", "bg-fill-1 controls-on-fill", "bg-fill-2 controls-on-fill", "bg-raised shadow-xs"].map((ground) => (
            <div key={ground} className={`flex h-44 items-center gap-8 rounded-item px-12 ${ground}`}>
              <Tag onClick={none}>team:payments</Tag>
              <Tag onRemove={none}>checkout</Tag>
              <OnlyThere />
              <OnOrOff />
            </div>
          ))}
        </div>
      </StateSection>
    </>
  );
}
