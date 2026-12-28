import { useEffect, useRef, useState } from "react";
import { Avatar, Combobox, List, SettingsGroup, SettingsRow, Toolbar, icons, type ComboboxOption } from "@logicplanes/kaeso-ui";
import { keys, members, models } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";
import { FIELD_STATES, StateGrid } from "~/lib/state-grid";

const people: ComboboxOption[] = members.map(({ id, name, email }) => ({
  value: id,
  label: name,
  description: email,
  leading: <Avatar name={name} size={20} decorative />,
}));
const options: ComboboxOption[] = models.map((m) => ({ value: m.model, label: m.model, description: m.name }));
const paths: ComboboxOption[] = ["/v1/responses", "/v1/chat/completions", "/v1/messages", "/v1/embeddings"].map((p) => ({ value: p, label: p }));
const zones: ComboboxOption[] = [
  ["UTC", "GMT+0"],
  ["America/Los_Angeles", "GMT-7"],
  ["America/New_York", "GMT-4"],
  ["America/Sao_Paulo", "GMT-3"],
  ["Asia/Kolkata", "GMT+5:30"],
  ["Asia/Shanghai", "GMT+8"],
  ["Asia/Tokyo", "GMT+9"],
  ["Australia/Sydney", "GMT+11"],
  ["Europe/Berlin", "GMT+2"],
  ["Europe/London", "GMT+1"],
  ["Europe/Zurich", "GMT+2"],
].map(([zone = "", offset]) => ({ value: zone, label: zone, meta: offset }));

export const meta = {
  title: "Combobox",
  description: "One or several out of a list one searches by typing: a member, a model, a time zone.",
  group: "Fields",
  entry: "combobox",
  import: "Combobox",
  keyboard: [
    ["Up Down", "Opens the list and moves through it"],
    ["Type", "Searches; over a chosen name it takes its place"],
    ["Enter", "Chooses"],
    ["Escape", "Closes and brings the choice back"],
    ["Left", "With several: moves to the last chip, where Backspace removes it"],
  ],
  a11y: [
    "role=combobox with a listbox; that results load or are missing is announced through a status region.",
    "Takes label, description and error like Input; in a settings row or a toolbar pass aria-label.",
    "While a choice is saved, pass busy instead of disabled: the focus stays where it is.",
  ],
  instead: [
    { when: "A dozen choices or fewer, all known by name", use: "select" },
    { when: "A model, with its provider, price and context", use: "model-picker" },
    { when: "Several values nobody has a list of, such as email addresses", use: "tag-input" },
    { when: "Words to find rows of a list with", use: "input" },
  ],
};
export const examples = [
  { id: "member", title: "Member", fn: "Member" },
  { id: "bar", title: "In a toolbar", fn: "InABar" },
  { id: "row", title: "In a settings row, saved at once", fn: "InARow" },
  { id: "server", title: "Searched on a server", fn: "OnAServer" },
];
export function Member() {
  return (
    <div className="w-320">
      <Combobox label="Member" options={people} placeholder="Choose a member" defaultValue="usr_lin" />
    </div>
  );
}
export function InABar() {
  const [owner, setOwner] = useState<string | null>(null);
  const name = members.find((m) => m.id === owner)?.name;
  return (
    <div className="w-full">
      <Toolbar aria-label="Keys">
        <div className="w-200">
          <Combobox size="sm" aria-label="Whose keys" clearable placeholder="Everyone's keys" options={people} value={owner} onValueChange={setOwner} />
        </div>
      </Toolbar>
      <List
        aria-label="Keys"
        items={keys
          .filter((k) => !name || k.owner === name)
          .slice(0, 4)
          .map((k) => ({ id: k.id, title: k.name, meta: k.owner }))}
      />
    </div>
  );
}
export function InARow() {
  const [zone, setZone] = useState("Europe/Zurich");
  const [saving, setSaving] = useState(false);
  const answer = useRef(0);
  const save = (next: string | null) => {
    if (!next) return;
    setZone(next);
    setSaving(true);
    window.clearTimeout(answer.current);
    answer.current = window.setTimeout(() => setSaving(false), 1200);
  };
  return (
    <div className="w-full">
      <SettingsGroup>
        <SettingsRow
          title="Time zone for limits"
          description="Daily, weekly and monthly limits start over in it."
          control={
            <div className="w-200">
              <Combobox size="sm" aria-label="Time zone for limits" options={zones} value={zone} busy={saving} onValueChange={save} />
            </div>
          }
        />
      </SettingsGroup>
    </div>
  );
}
export function OnAServer() {
  const [query, setQuery] = useState("");
  const [answered, setAnswered] = useState<{ query: string; people: ComboboxOption[] } | null>(null);
  useEffect(() => {
    const timer = window.setTimeout(
      () => setAnswered({ query, people: people.filter((p) => `${p.label} ${String(p.description)}`.toLowerCase().includes(query.toLowerCase())) }),
      700,
    );
    return () => window.clearTimeout(timer);
  }, [query]);
  return (
    <div className="w-320">
      <Combobox
        label="Owner"
        optional
        options={answered?.people ?? []}
        placeholder="Search users"
        loading={answered?.query !== query}
        searchDelay={250}
        onInputValueChange={setQuery}
      />
    </div>
  );
}
export const kinds = [
  { name: "Several", says: "each a chip one can take out again", fn: "Several" },
  { name: "Any text", says: "where the list only suggests", fn: "AnyText" },
  { name: "Something new", says: "one can add while searching", fn: "Create" },
  { name: "Emptied again", says: "with a cross, where nothing chosen means everything", fn: "Emptied" },
];
export const conditions = [
  { name: "Nothing chosen", fn: "Unset" },
  { name: "Wrong", fn: "Wrong" },
  { name: "Off, with the reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
  { name: "Saving", fn: "Saving" },
];
export function Several() {
  return (
    <div className="w-240">
      <Combobox multiple label="Models" options={options} placeholder="Add a model" defaultValue={["gpt-6-luna", "claude-haiku-5-5"]} />
    </div>
  );
}
export function AnyText() {
  return (
    <div className="w-240">
      <Combobox freeText label="Endpoint" leadingIcon={icons.route} options={paths} placeholder="/v1/…" defaultValue="/v1/responses" />
    </div>
  );
}
export function Create() {
  const [aliases, setAliases] = useState<ComboboxOption[]>(["checkout", "support"].map((a) => ({ value: a, label: a })));
  const [alias, setAlias] = useState<string | null>(null);
  return (
    <div className="w-240">
      <Combobox
        label="Alias"
        options={aliases}
        placeholder="Find or add an alias"
        value={alias}
        onValueChange={setAlias}
        onCreate={(name) => {
          setAliases((known) => [...known, { value: name, label: name }]);
          setAlias(name);
        }}
      />
    </div>
  );
}
export function Emptied() {
  return (
    <div className="w-240">
      <Combobox label="Whose keys" clearable options={people} placeholder="Everyone's keys" defaultValue="usr_mira" />
    </div>
  );
}
export function Unset() {
  return (
    <div className="w-240">
      <Combobox label="Member" options={people} placeholder="Choose a member" />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-240">
      <Combobox label="Fallback" options={options} placeholder="Search models" error="Choose a model that is on in this project." />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-240">
      <Combobox label="Time zone" options={zones} defaultValue="Europe/Zurich" disabled disabledReason="Set for the whole instance." />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-240">
      <Combobox label="Member" options={people} defaultValue="usr_lin" readOnly />
    </div>
  );
}
export function Saving() {
  return (
    <div className="w-240">
      <Combobox label="Time zone" options={zones} defaultValue="Europe/Zurich" busy />
    </div>
  );
}

const sizes = ["sm", "md", "lg", "xl"] as const;

export function States() {
  return (
    <>
      <StateGrid
        title="States"
        kinds={[
          { label: "chosen", id: "chosen" },
          { label: "empty", id: "empty" },
          { label: "several", id: "several" },
        ]}
        states={[...FIELD_STATES, { label: "Saving", id: "saving", props: { busy: true } }]}
        render={(k, p) => (
          <div className="w-200">
            {k.id === "several" ? (
              <Combobox multiple aria-label="Models" options={options} defaultValue={["gpt-6.2-sol"]} {...p} />
            ) : (
              <Combobox aria-label="Member" options={people} placeholder="Any member" defaultValue={k.id === "chosen" ? "usr_lin" : null} {...p} />
            )}
          </div>
        )}
      />
      <StateSection title="Sizes">
        <div className="grid w-440 grid-cols-2 gap-12">
          {sizes.map((size) => (
            <Combobox key={size} aria-label={`Member, ${size}`} size={size} options={people} defaultValue="usr_ada" />
          ))}
          {sizes.map((size) => (
            <Combobox key={size} aria-label={`No member, ${size}`} size={size} options={people} placeholder="Choose a member" />
          ))}
          {sizes.map((size) => (
            <Combobox key={size} multiple aria-label={`Models, ${size}`} size={size} options={options} placeholder="Add" defaultValue={["gpt-6.2-sol"]} />
          ))}
        </div>
      </StateSection>
      <StateSection title="Long values and errors">
        <div className="flex w-280 flex-col gap-12">
          <Combobox
            aria-label="Project"
            options={[{ value: "long", label: "A project whose name is much longer than any column has room for" }]}
            defaultValue="long"
            clearable
          />
          <Combobox
            multiple
            aria-label="Projects"
            placeholder="Add a project"
            options={[
              { value: "long", label: "A project whose name is much longer than any column has room for" },
              { value: "checkout", label: "Checkout assistant" },
              { value: "support", label: "Support triage" },
            ]}
            defaultValue={["checkout", "support", "long"]}
          />
          <Combobox multiple aria-label="Models, read only" options={options} defaultValue={["gpt-6.2-sol", "gpt-6-luna"]} readOnly />
          <Combobox freeText aria-label="Path" options={paths} defaultValue="v1/responses" error="Start the path with a slash: /v1/responses." />
        </div>
      </StateSection>
    </>
  );
}
