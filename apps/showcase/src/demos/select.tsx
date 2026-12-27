import { useRef, useState } from "react";
import { List, Select, SettingsGroup, SettingsRow, Toolbar, icons, type SelectOption } from "@logicplanes/kaeso-ui";
import { members } from "~/fixtures/kaeso";
import { Matrix, StateSection } from "~/lib/states";
import { FIELD_STATES, StateGrid } from "~/lib/state-grid";

const retention: SelectOption[] = [
  { value: "7", label: "7 days" },
  { value: "30", label: "30 days" },
  { value: "90", label: "90 days" },
  { value: "365", label: "1 year" },
];
const roles: SelectOption[] = [
  { value: "owner", label: "Owner", description: "Everything, including billing and deleting the organization.", group: "Organization" },
  { value: "admin", label: "Admin", description: "Members, projects, provider keys and security.", group: "Organization" },
  { value: "developer", label: "Developer", description: "Keys, models and logs in their projects.", group: "Project" },
  { value: "viewer", label: "Viewer", description: "Read usage and logs without content.", group: "Project" },
];
const delivery: SelectOption[] = [
  { value: "now", label: "Now" },
  { value: "daily", label: "Daily" },
  { value: "off", label: "Off" },
];

export const meta = {
  title: "Select",
  description: "One of several known answers: a role, a period, a region.",
  group: "Fields",
  entry: "select",
  import: "Select",
  keyboard: [
    ["Enter Space", "Opens"],
    ["Up Down", "Moves"],
    ["Type", "Jumps to an option"],
    ["Escape", "Closes and returns focus"],
  ],
  a11y: [
    "Takes label, description and error like Input; in a settings row or a toolbar pass aria-label.",
    "While a choice is saved, pass loading instead of disabled: the focus stays where it is.",
    "disabledReason keeps a disabled select in the tab order, so the reason can be read.",
    "A value that is cut off, and all that “+2” stands for, are its tooltip and its description.",
  ],
  instead: [
    { when: "Up to five choices that are worth seeing", use: "segmented" },
    { when: "A list one has to search", use: "combobox" },
    { when: "Something that is on or off", use: "switch" },
    { when: "A button that does something", use: "menu" },
  ],
};
export const examples = [
  { id: "retention", title: "Log retention", fn: "Retention" },
  { id: "bar", title: "In a toolbar", fn: "InABar" },
  { id: "row", title: "In a settings row, saved at once", fn: "InARow" },
  { id: "form", title: "In a form", fn: "InAForm" },
];
export function Retention() {
  return (
    <div className="w-280">
      <Select label="Log retention" options={retention} defaultValue="30" fullWidth />
    </div>
  );
}
export function InABar() {
  const [role, setRole] = useState("");
  const rows = members.filter((m) => !role || m.preset === role);
  return (
    <div className="w-full">
      <Toolbar aria-label="Members">
        <Select
          size="sm"
          aria-label="Role"
          value={role}
          onValueChange={setRole}
          options={[{ value: "", label: "Every role" }, ...["Owner", "Admin", "Developer", "Viewer"].map((name) => ({ value: name, label: name }))]}
        />
      </Toolbar>
      <List aria-label="Members" items={rows.map(({ id, name, preset }) => ({ id, title: name, meta: preset }))} />
    </div>
  );
}
export function InARow() {
  const [value, setValue] = useState("now");
  const [saving, setSaving] = useState(false);
  const answer = useRef(0);
  const save = (next: string) => {
    setValue(next);
    setSaving(true);
    window.clearTimeout(answer.current);
    answer.current = window.setTimeout(() => setSaving(false), 1200);
  };
  return (
    <div className="w-full">
      <SettingsGroup>
        <SettingsRow
          title="Budget alerts"
          description="When a budget you're responsible for crosses a threshold."
          control={<Select size="sm" aria-label="Budget alerts" options={delivery} value={value} loading={saving} onValueChange={save} />}
        />
      </SettingsGroup>
    </div>
  );
}
export function InAForm() {
  return (
    <div className="flex w-360 flex-col gap-16">
      <Select label="Role" options={roles} defaultValue="developer" fullWidth />
      <Select label="Region" options={regions} placeholder="Choose a region" error="Choose where the logs are kept." fullWidth />
      <Select label="Expires" optional options={retention} fullWidth />
    </div>
  );
}
const regions: SelectOption[] = [
  { value: "eu", label: "Europe" },
  { value: "us", label: "United States" },
];
const providers: SelectOption[] = [
  { value: "openai", label: "OpenAI" },
  { value: "anthropic", label: "Anthropic" },
  { value: "gemini-agent-platform", label: "Gemini Enterprise Agent Platform" },
];
export const kinds = [
  { name: "With a sentence", says: "where a name alone doesn't say enough", fn: "Sentences" },
  { name: "Several", says: "where more than one may be chosen", fn: "Several" },
  { name: "Quiet", says: "for words inside a row, darker as the head of a column", fn: "Quiet" },
];
export const conditions = [
  { name: "Nothing chosen", fn: "Unset" },
  { name: "Wrong", fn: "Wrong" },
  { name: "Off, with the reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
  { name: "Saving", fn: "Saving" },
];
export function Sentences() {
  return <Select aria-label="Role" options={roles} defaultValue="developer" icon={icons.members} />;
}
export function Several() {
  return (
    <div className="w-240">
      <Select multiple aria-label="Providers" placeholder="All providers" options={providers} defaultValue={["openai", "anthropic"]} fullWidth />
    </div>
  );
}
export function Quiet() {
  return (
    <div className="flex items-center gap-8">
      <Select
        appearance="ghost"
        size="sm"
        aria-label="First day of the week"
        options={[
          { value: "mon", label: "Monday" },
          { value: "sun", label: "Sunday" },
        ]}
        defaultValue="mon"
      />
      <Select appearance="header" size="sm" aria-label="Model" options={longList.slice(0, 5)} defaultValue="gpt-6.2-sol" />
    </div>
  );
}
export function Unset() {
  return (
    <div className="w-240">
      <Select label="Log retention" options={retention} fullWidth />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-240">
      <Select label="Region" options={regions} placeholder="Choose a region" error="Choose where the logs are kept." fullWidth />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-240">
      <Select label="Log retention" options={retention} defaultValue="30" disabled disabledReason="Set for the whole instance." fullWidth />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-240">
      <Select label="Log retention" options={retention} defaultValue="30" readOnly fullWidth />
    </div>
  );
}
export function Saving() {
  return (
    <div className="w-240">
      <Select label="Log retention" options={retention} defaultValue="30" loading fullWidth />
    </div>
  );
}
const longList: SelectOption[] = [
  { value: "gpt-6.2-sol", label: "GPT-6.2 Sol", group: "OpenAI" },
  { value: "gpt-6-luna", label: "GPT-6 Luna", group: "OpenAI" },
  { value: "gpt-6.1-terra", label: "GPT-6.1 Terra", group: "OpenAI" },
  { value: "gpt-4.1", label: "GPT-4.1", group: "OpenAI" },
  { value: "o3", label: "o3", group: "OpenAI" },
  { value: "o4-mini", label: "o4-mini", group: "OpenAI" },
  { value: "claude-opus-5-6", label: "Claude Opus 5.6", group: "Anthropic" },
  { value: "claude-sonnet-5-6", label: "Claude Sonnet 5.6", group: "Anthropic" },
  { value: "claude-haiku-5-5", label: "Claude Haiku 5.5", group: "Anthropic" },
  { value: "claude-3-5-haiku", label: "Claude Haiku 3.5 (retired on 19 February 2026)", group: "Anthropic", disabled: true },
  { value: "deepseek-chat", label: "DeepSeek V3.2", group: "DeepSeek" },
  { value: "deepseek-reasoner", label: "DeepSeek V3.2 Reasoner, with thinking turned on for every request", group: "DeepSeek" },
];

export function States() {
  return (
    <>
      <StateSection title="Open list">
        <div className="h-560">
          <Select aria-label="Model" options={longList} defaultValue="deepseek-reasoner" open />
        </div>
      </StateSection>
      <StateGrid
        title="States"
        kinds={[
          { label: "default", id: "default" },
          { label: "ghost", id: "ghost" },
          { label: "header", id: "header" },
        ]}
        states={[
          ...FIELD_STATES,
          { label: "Pressed", id: "pressed", props: { "data-force": "pressed" } },
          { label: "Open", id: "open", props: { "data-force": "open" } },
          { label: "Saving", id: "saving", props: { loading: true } },
          { label: "Placeholder", id: "placeholder", props: { defaultValue: null } },
        ]}
        render={(k, p) => <Select aria-label="Retention" appearance={k.id as "default"} size="sm" options={retention} defaultValue="7" {...p} />}
      />
      <Matrix
        title="Sizes"
        rows={(["sm", "md", "lg", "xl"] as const).map((s) => ({ label: s }))}
        columns={[{ label: "Value", props: {} }]}
        render={(r) => <Select aria-label="Retention" size={r.label as "sm"} options={retention} defaultValue="90" />}
      />
      <StateSection title="Errors, placeholders and long values">
        <div className="flex w-280 flex-col gap-16">
          <Select label="Log retention" options={retention} error="Choose how long request logs are kept." fullWidth />
          <Select label="Log retention" options={retention} disabled fullWidth />
          <div className="w-120">
            <Select
              multiple
              aria-label="Providers"
              placeholder="All providers"
              options={providers}
              defaultValue={["gemini-agent-platform", "openai", "anthropic"]}
              fullWidth
            />
          </div>
          <Select aria-label="Model" options={longList} defaultValue="deepseek-reasoner" fullWidth />
          <Select aria-label="Model" options={longList} defaultValue="deepseek-reasoner" fullWidth readOnly />
        </div>
      </StateSection>
    </>
  );
}
