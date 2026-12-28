import { Button, Input, Kbd, Text } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Kbd",
  description: "The keys that do something faster than the pointer, named as they are on the keyboard in front of you.",
  group: "Small marks",
  entry: "kbd",
  import: "Kbd",
  a11y: [
    "A symbol such as ⌘ is hidden from screen readers and its name (“Command”) is read instead; letters need no extra name.",
    "Inside a button, the shortcut stays out of the button's name, which is its visible label.",
  ],
  instead: [
    { when: "What can be done, each with its keys, to search and to run", use: "command-palette" },
    { when: "The keys of an action in a menu: give them to the item", use: "menu" },
    { when: "The keys of a button that shows only an icon", use: "tooltip" },
    { when: "Something to type, not to press", use: "code" },
  ],
};
export const examples = [
  { id: "shortcuts", title: "A list of shortcuts", fn: "Shortcuts" },
  { id: "sentence", title: "In a sentence", fn: "Sentence", description: "The lines keep their height, and a shortcut is never torn apart." },
];
export const kinds = [
  { name: "One key", says: "pressed alone", fn: "OneKey" },
  { name: "Keys together", says: "held at the same time", fn: "Together" },
  { name: "Keys in turn", says: "pressed one after the other", fn: "InARow" },
  { name: "In a field", says: "until somebody types in it", fn: "InAField" },
  { name: "In a button", says: "in the color of its words", fn: "InAButton" },
  { name: "Without a cap", says: "in a menu, a tooltip or the search window, where a column of caps would shout", fn: "Plain" },
];
export const conditions = [
  { name: "On a button that is off", fn: "Off" },
  { name: "A long name", fn: "LongName" },
];
export function Shortcuts() {
  const shortcuts = [
    { does: "Search and commands", keys: ["mod", "k"] },
    { does: "Create on this page", keys: ["c"] },
    { does: "Request logs", keys: [["g"], ["l"]] },
    { does: "Redo in the route editor", keys: ["mod", "shift", "z"] },
    { does: "Close a dialog or panel", keys: ["esc"] },
  ];
  return (
    <dl className="grid w-400 max-w-full grid-cols-[1fr_auto] items-center gap-x-24 gap-y-12">
      {shortcuts.map(({ does, keys }) => (
        <div key={does} className="contents">
          <dt>
            <Text>{does}</Text>
          </dt>
          <dd className="flex justify-end">
            <Kbd keys={keys} />
          </dd>
        </div>
      ))}
    </dl>
  );
}
export function Sentence() {
  return (
    <p className="max-w-prose text-body text-fg-secondary">
      Press <Kbd keys={["mod", "k"]} /> from any page to find a key, a model or a person. <Kbd keys={[["g"], ["l"]]} /> opens the request logs, <Kbd>j</Kbd> and{" "}
      <Kbd>k</Kbd> go through them, and <Kbd>esc</Kbd> closes what is open.
    </p>
  );
}
export function OneKey() {
  return <Kbd>esc</Kbd>;
}
export function Together() {
  return <Kbd keys={["mod", "k"]} />;
}
export function InARow() {
  return <Kbd keys={[["g"], ["l"]]} />;
}
export function InAField() {
  return (
    <div className="w-240 max-w-full">
      <Input type="search" size="sm" aria-label="Search keys" placeholder="Search keys" shortcut={["/"]} />
    </div>
  );
}
export function InAButton() {
  return (
    <div className="flex flex-wrap items-center justify-center gap-8">
      <Button shortcut={["mod", "z"]}>Undo</Button>
      <Button variant="primary" shortcut={["mod", "s"]}>
        Save
      </Button>
    </div>
  );
}
export function Plain() {
  const pages = [
    { name: "Request logs", key: "l" },
    { name: "Models", key: "m" },
  ];
  return (
    <div className="flex w-200 max-w-full flex-col gap-8">
      {pages.map(({ name, key }) => (
        <div key={key} className="flex items-center justify-between">
          <Text>{name}</Text>
          <Kbd keys={[["g"], [key]]} tone="plain" className="text-fg-secondary" />
        </div>
      ))}
    </div>
  );
}
export function Off() {
  return (
    <div className="flex flex-wrap items-center justify-center gap-8">
      <Button disabled shortcut={["mod", "z"]}>
        Undo
      </Button>
      <Button disabled variant="primary" shortcut={["mod", "s"]}>
        Save
      </Button>
    </div>
  );
}
export function LongName() {
  return <Kbd keys={["shift", "Page down"]} />;
}

export function States() {
  return (
    <>
      <StateSection title="Keys">
        <div className="flex flex-wrap items-center gap-8">
          {["mod", "shift", "alt", "ctrl", "enter", "backspace", "tab", "esc", "up", "down", "left", "right", "k", "m", "i", "/", "[", "?"].map((k) => (
            <Kbd key={k}>{k}</Kbd>
          ))}
        </div>
      </StateSection>
      <StateSection title="Shortcuts, with a cap and without">
        <div className="flex flex-col items-start gap-12">
          <div className="flex flex-wrap items-center gap-24">
            <Together />
            <InARow />
            <LongName />
          </div>
          <div className="flex flex-wrap items-center gap-24 text-fg-secondary">
            <Kbd keys={["mod", "k"]} tone="plain" />
            <Kbd keys={[["g"], ["l"]]} tone="plain" />
            <Kbd keys={["shift", "Page down"]} tone="plain" />
          </div>
        </div>
      </StateSection>
      <StateSection title="In buttons">
        <div className="flex flex-col items-start gap-12">
          {[false, true].map((disabled) => (
            <div key={String(disabled)} className="flex flex-wrap items-center gap-12">
              {(["secondary", "primary", "danger", "ghost"] as const).map((variant) => (
                <Button key={variant} variant={variant} disabled={disabled} shortcut={["mod", "enter"]}>
                  Send
                </Button>
              ))}
            </div>
          ))}
        </div>
      </StateSection>
      <StateSection title="In sentences and fields">
        <div className="flex w-400 max-w-full flex-col gap-16">
          <Sentence />
          <InAField />
          <Input type="search" size="sm" disabled aria-label="Search keys, off" placeholder="Search keys" shortcut={["/"]} />
        </div>
      </StateSection>
      <StateSection title="On every surface">
        <div className="flex flex-wrap items-center gap-12">
          {["bg-panel", "bg-raised shadow-xs", "bg-side", "bg-fill-1", "bg-fill-2"].map((ground) => (
            <span key={ground} className={`rounded-group p-12 ${ground}`}>
              <Together />
            </span>
          ))}
          <span className="rounded-group bg-ink p-12 text-on-ink">
            <Kbd keys={["mod", "k"]} tone="inherit" />
          </span>
        </div>
      </StateSection>
    </>
  );
}
