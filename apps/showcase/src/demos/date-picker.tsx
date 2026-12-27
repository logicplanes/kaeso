import { useState } from "react";
import { Calendar, DEFAULT_RANGE_PRESETS, DatePicker, DateRangePicker, Input, List, Select, TimeInput, Toolbar, type DateRange } from "@logicplanes/kaeso-ui";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "DatePicker",
  description: "A day, a period or a time of day: when a key expires, which days a chart shows, when a report is sent.",
  group: "Fields",
  entry: "date-picker",
  import: "DatePicker, DateRangePicker, Calendar, TimeInput",
  keyboard: [
    ["Arrows", "Move between days"],
    ["Page Up Page Down", "Previous and next month"],
    ["Shift Page Up Page Down", "Previous and next year"],
    ["Enter", "Chooses the day, and takes a typed one"],
    ["Up Down", "Move between the range's presets"],
  ],
  a11y: [
    "The calendar is a grid with day names; a typed day is an alternative to pointing: 2026-10-12, 12.10.2026 or 12 Oct 2026.",
    "The calendar, the trigger and the typed fields name the same day, in the viewer's calendar.",
    "A field's label names the trigger and the date or range it shows is its description; without a label, the trigger is named by what it shows and its aria-label is its description.",
    "disabledReason keeps a picker that is off in the tab order, so the reason can be read.",
  ],
  instead: [
    { when: "A few periods that are all worth seeing", use: "segmented" },
    { when: "Answers such as “In 30 days” or “Never”", use: "select" },
    { when: "A number of days", use: "number-input" },
  ],
};
export const examples = [
  { id: "single", title: "Expires", fn: "Single" },
  { id: "bar", title: "In a toolbar", fn: "InABar" },
  { id: "form", title: "In a form", fn: "InAForm" },
];
export function Single() {
  return (
    <div className="w-280">
      <DatePicker label="Expires" defaultValue={new Date(2027, 0, 14)} fullWidth />
    </div>
  );
}
const events = [
  { id: "1", title: "Ada Okafor created the key checkout-web", day: new Date(2027, 0, 12), meta: "12 Jan 2027" },
  { id: "2", title: "Lin Park changed the budget of Checkout assistant", day: new Date(2027, 0, 4), meta: "4 Jan 2027" },
  { id: "3", title: "Tomás Ruiz added the model claude-haiku-5-5", day: new Date(2026, 11, 30), meta: "30 Dec 2026" },
  { id: "4", title: "Mira Sato turned off request content", day: new Date(2026, 11, 14), meta: "14 Dec 2026" },
];
export function InABar() {
  const [days, setDays] = useState<DateRange | null>({ from: new Date(2026, 11, 28), to: new Date(2027, 0, 12) });
  const shown = events.filter(({ day: at }) => !days?.from || (at >= days.from && at <= (days.to ?? days.from)));
  return (
    <div className="w-full">
      <Toolbar aria-label="Audit log">
        <DateRangePicker size="sm" aria-label="Days" placeholder="Any day" clearable value={days} onValueChange={setDays} />
      </Toolbar>
      <List aria-label="Audit log" items={shown.map(({ id, title, meta: at }) => ({ id, title, meta: at }))} />
    </div>
  );
}
export function InAForm() {
  const [expires, setExpires] = useState("date");
  return (
    <div className="flex w-360 flex-col gap-16">
      <Input label="Name" defaultValue="checkout-web" />
      <Select
        label="Expires"
        fullWidth
        value={expires}
        onValueChange={setExpires}
        options={[
          { value: "30", label: "In 30 days" },
          { value: "date", label: "On a date" },
          { value: "never", label: "Never" },
        ]}
      />
      {expires === "date" && <DatePicker label="Expiry date" fullWidth description="The key stops working at the start of this day (UTC)." />}
    </div>
  );
}
export const kinds = [
  { name: "A period", says: "with the usual ones a press away", fn: "Period" },
  { name: "A time of day", says: "for what happens daily", fn: "Time" },
  { name: "Emptied again", says: "with a cross, where nothing chosen means everything", fn: "Emptied" },
  { name: "The calendar alone", says: "on a page that has room for it", fn: "Alone", wide: true },
];
export const conditions = [
  { name: "Nothing chosen", fn: "Unset" },
  { name: "Wrong", fn: "Wrong" },
  { name: "Off, with the reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
];
export function Period() {
  const [preset, setPreset] = useState<string | null>("Last 30 days");
  const [value, setValue] = useState<DateRange | null>(() => DEFAULT_RANGE_PRESETS.find((p) => p.id === "Last 30 days")?.range() ?? null);
  return (
    <DateRangePicker
      aria-label="Period"
      value={value}
      preset={preset}
      onValueChange={(next, from) => {
        setValue(next);
        setPreset(from.preset);
      }}
    />
  );
}
export function Time() {
  return <TimeInput label="Daily report at" defaultValue="09:30" utc />;
}
export function Emptied() {
  return <DatePicker label="Ends" optional defaultValue={new Date(2027, 0, 14)} />;
}
export function Alone() {
  const [days, setDays] = useState<DateRange>({ from: new Date(2027, 0, 5), to: new Date(2027, 0, 14) });
  return <Calendar mode="range" defaultMonth={new Date(2027, 0, 1)} selected={days} onSelect={(next) => next && "from" in next && setDays(next)} />;
}
export function Unset() {
  return (
    <div className="w-240">
      <DatePicker label="Expires" fullWidth />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-240">
      <DatePicker label="Expires" fullWidth defaultValue={new Date(2026, 9, 1)} error="Choose a date after today." />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-240">
      <DatePicker label="Expires" fullWidth defaultValue={new Date(2027, 0, 14)} disabled disabledReason="Set for the whole organization." />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-240">
      <DatePicker label="Expires" fullWidth defaultValue={new Date(2027, 0, 14)} readOnly />
    </div>
  );
}
const day = new Date(2026, 9, 12);
const range = { from: new Date(2026, 11, 28), to: new Date(2027, 0, 12) };

function Trigger({ row, props }: { row: string; props: Record<string, unknown> }) {
  if (row === "range") return <DateRangePicker aria-label="Period" size="sm" value={range} preset="Last 30 days" {...props} />;
  return <DatePicker aria-label="Expires" size="sm" {...(row === "date" ? { defaultValue: day } : {})} {...props} />;
}

export function States() {
  return (
    <>
      <Matrix
        title="Trigger"
        rows={[{ label: "date" }, { label: "range" }, { label: "empty" }]}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
        ]}
        render={(r, p) => <Trigger row={r.label} props={p} />}
      />
      <Matrix
        title="Focus, open and clearable"
        rows={[{ label: "date" }, { label: "range" }, { label: "empty" }]}
        columns={[
          { label: "Focus", props: { "data-force": "focus" } },
          { label: "Open", props: { "data-force": "open" } },
          { label: "Clearable", props: { clearable: true } },
        ]}
        render={(r, p) => <Trigger row={r.label} props={p} />}
      />
      <Matrix
        title="Off and read only"
        rows={[{ label: "date" }, { label: "range" }, { label: "empty" }]}
        columns={[
          { label: "Disabled", props: { disabled: true } },
          { label: "Off, with the reason", props: { disabled: true, disabledReason: "Set for the whole organization." } },
          { label: "Read only", props: { readOnly: true } },
        ]}
        render={(r, p) => <Trigger row={r.label} props={p} />}
      />
      <StateSection title="Sizes and errors">
        <div className="flex flex-col items-start gap-12">
          <DatePicker aria-label="Small" size="sm" defaultValue={day} />
          <DatePicker aria-label="Medium" defaultValue={day} />
          <DatePicker aria-label="Large" size="lg" defaultValue={day} />
          <DatePicker aria-label="Extra large" size="xl" defaultValue={day} clearable />
          <div className="w-120">
            <DateRangePicker aria-label="Too narrow" size="sm" fullWidth defaultValue={range} clearable />
          </div>
          <DatePicker label="Expires" error="Choose a date after today." defaultValue={new Date(2026, 9, 1)} />
        </div>
      </StateSection>
      <StateSection title="Calendar">
        <div className="flex flex-wrap gap-32">
          <Calendar month={new Date(2026, 9, 1)} selected={new Date(2026, 9, 14)} disabled={(d) => d > new Date(2026, 9, 24)} />
          <Calendar mode="range" month={new Date(2026, 9, 1)} selected={{ from: new Date(2026, 9, 4), to: new Date(2026, 9, 12) }} />
        </div>
      </StateSection>
      <StateSection title="Time">
        <div className="flex flex-col items-start gap-12">
          <TimeInput aria-label="Time" defaultValue="09:30" />
          <TimeInput aria-label="Focus" defaultValue="23:05" data-force="focus" utc />
          <TimeInput aria-label="Disabled" defaultValue="09:30" disabled />
          <TimeInput aria-label="Read only" defaultValue="09:30" readOnly />
          <TimeInput label="Send at" defaultValue="07:45" error="Choose a time inside the maintenance window." />
        </div>
      </StateSection>
    </>
  );
}
