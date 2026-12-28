import { useState } from "react";
import { Input, NumberInput, Select, SettingsGroup, SettingsRow } from "@logicplanes/kaeso-ui";
import { LocaleProvider } from "@logicplanes/kaeso-ui/i18n";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";
import { FIELD_STATES, StateGrid } from "~/lib/state-grid";

export const meta = {
  title: "NumberInput",
  description: "A number to set: days to keep, seconds to wait, an amount to spend.",
  group: "Fields",
  entry: "input",
  import: "NumberInput",
  keyboard: [
    ["Up Down", "One step more or less"],
    ["Shift Up", "Ten steps, as with Page Up and Page Down"],
    ["Tab", "Moves past the field; the steppers are not tab stops, since the arrows do the same"],
  ],
  a11y: [
    "The value is a decimal string, so money never passes through a float.",
    "A comma or a point is the decimal sign, whichever the phone's keypad has; once the field is left, the number stands as the page's language writes it.",
    "Thousands separators appear on blur and are removed while editing; what Tab selected stays selected.",
    "The input is a spin button: screen readers hear its value with the unit, its limits, and that the arrow keys change it.",
    "A held stepper goes on by itself and stops at the lowest or highest number.",
  ],
  instead: [
    { when: "One of a few fixed numbers, such as 7, 30 or 90 days", use: "segmented" },
    { when: "A value one tries out by feel, such as the temperature", use: "slider" },
    { when: "An id, a code or a year", use: "input" },
    { when: "A day or a time", use: "date-picker" },
  ],
};
export const examples = [
  { id: "retention", title: "Days to keep", fn: "Retention" },
  { id: "form", title: "In a form", fn: "InAForm" },
  { id: "row", title: "In a settings row", fn: "InARow" },
];
export function Retention() {
  const [days, setDays] = useState("90");
  return (
    <div className="w-360">
      <NumberInput
        label="Keep request logs"
        description="Older entries are deleted every night."
        integer
        min="1"
        max="3650"
        unit="days"
        value={days}
        onValueChange={setDays}
      />
    </div>
  );
}
export function InAForm() {
  return (
    <div className="grid w-440 max-w-full gap-16 sm:grid-cols-2">
      <NumberInput label="Amount" prefix="$" hideStepper min="0" step="0.01" defaultValue="1250.00" />
      <Select
        label="Period"
        fullWidth
        defaultValue="month"
        options={[
          { value: "day", label: "Day" },
          { value: "week", label: "Week" },
          { value: "month", label: "Month" },
        ]}
      />
    </div>
  );
}
export function InARow() {
  return (
    <div className="w-full">
      <SettingsGroup>
        {[
          { title: "Metadata", description: "Timing, tokens, cost and errors.", days: "90" },
          { title: "Content", description: "Request and reply bodies.", days: "30" },
        ].map(({ title, description, days }) => (
          <SettingsRow
            key={title}
            title={title}
            description={description}
            control={
              <div className="w-160">
                <NumberInput size="sm" aria-label={title} integer min="1" unit="days" defaultValue={days} />
              </div>
            }
          />
        ))}
      </SettingsGroup>
    </div>
  );
}
export const kinds = [
  { name: "A count", says: "one nudges up and down", fn: "Count" },
  { name: "Money", says: "one types, beside its currency", fn: "Money" },
  { name: "A large number", says: "one types, with its unit after it", fn: "Large" },
];
export const conditions = [
  { name: "At its highest", fn: "Highest" },
  { name: "Nothing entered", fn: "Empty" },
  { name: "Wrong", fn: "Wrong" },
  { name: "Off", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
];
export function Count() {
  return (
    <div className="w-200">
      <NumberInput label="Timeout" integer min="1" unit="seconds" defaultValue="30" />
    </div>
  );
}
export function Money() {
  return (
    <div className="w-200">
      <NumberInput label="Input price" prefix="$" hideStepper min="0" step="0.01" defaultValue="3.00" />
    </div>
  );
}
export function Large() {
  return (
    <div className="w-200">
      <NumberInput label="Token budget" integer hideStepper min="0" step="1000" unit="tokens" defaultValue="20000000" />
    </div>
  );
}
export function Highest() {
  return (
    <div className="w-200">
      <NumberInput label="Calls at once" integer min="1" max="16" defaultValue="16" />
    </div>
  );
}
export function Empty() {
  return (
    <div className="w-200">
      <NumberInput label="Output limit" integer hideStepper align="start" min="1" placeholder="Model default" />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-200">
      <NumberInput label="Content" integer unit="days" defaultValue="120" error="Content can't be kept longer than metadata." />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-200">
      <NumberInput label="Keep request logs" integer unit="days" disabled defaultValue="90" />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-200">
      <NumberInput label="Keep request logs" integer unit="days" readOnly defaultValue="90" />
    </div>
  );
}
const KINDS = [
  { label: "Money", id: "money" },
  { label: "Whole days", id: "days" },
];

export function States() {
  return (
    <>
      <StateGrid
        title="States × kinds"
        kinds={KINDS}
        states={FIELD_STATES}
        render={(k, p) => (
          <div className="w-200">
            {k.id === "money" ? (
              <NumberInput aria-label="Monthly budget" defaultValue="12500.50" unit="USD" {...p} />
            ) : (
              <NumberInput aria-label="Retention" integer defaultValue="90" unit="days" {...p} />
            )}
          </div>
        )}
      />
      <StateMatrix title="Limits, alignment and language" columns={["Value", "Note"]}>
        <StateRow label="At the minimum">
          <StateCell>
            <div className="w-200">
              <NumberInput aria-label="Budget at zero" defaultValue="0" min="0" unit="USD" data-force="hover" />
            </div>
          </StateCell>
          <StateCell>
            <span className="text-small text-fg-secondary">Decrease is off</span>
          </StateCell>
        </StateRow>
        <StateRow label="At the maximum">
          <StateCell>
            <div className="w-200">
              <NumberInput aria-label="Retention at the limit" integer defaultValue="365" max="365" unit="days" data-force="hover" />
            </div>
          </StateCell>
          <StateCell>
            <span className="text-small text-fg-secondary">Increase is off</span>
          </StateCell>
        </StateRow>
        <StateRow label="Beside its prefix">
          <StateCell>
            <div className="w-200">
              <NumberInput aria-label="Amount" prefix="$" hideStepper defaultValue="1250.00" />
            </div>
          </StateCell>
          <StateCell>
            <span className="text-small text-fg-secondary">No minus and plus: typed, not nudged</span>
          </StateCell>
        </StateRow>
        <StateRow label="German">
          <StateCell>
            <LocaleProvider locale="de" messages={{}}>
              <div className="w-200">
                <NumberInput aria-label="Monatsbudget" defaultValue="1250.5" unit="EUR" />
              </div>
            </LocaleProvider>
          </StateCell>
          <StateCell>
            <span className="text-small text-fg-secondary">1.250,5</span>
          </StateCell>
        </StateRow>
      </StateMatrix>
      <StateSection title="Sizes, under a plain input">
        <div className="flex w-240 flex-col gap-12">
          <Input aria-label="Plain input" defaultValue="Ends on this edge" align="end" />
          {(["sm", "md", "lg", "xl"] as const).map((s) => (
            <NumberInput key={s} size={s} aria-label={`Size ${s}`} defaultValue="1200" unit="USD" />
          ))}
        </div>
      </StateSection>
    </>
  );
}
