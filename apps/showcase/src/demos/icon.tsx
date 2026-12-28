import { useState } from "react";
import { Button, Icon, Tag, Tooltip, iconMeanings, icons, useCopy, type IconName } from "@logicplanes/kaeso-ui";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "Icon",
  description: "Kaeso's own icons: one for each thing, action and state, the same wherever one meets it. The Icons page has them all, to search and to copy.",
  group: "Small marks",
  entry: "icon",
  import: "Icon, icons, iconMeanings",
  a11y: [
    "Beside a word an icon is decorative and hidden. Pass label where it says something no word says.",
    "Where the system sets the colors, an icon has the color of the text around it.",
  ],
  instead: [
    { when: "A person, a project or a service account", use: "avatar" },
    { when: "A company's or an app's logo", use: "provider-and-model" },
    { when: "How something is, in a word", use: "status" },
    { when: "Something is under way", use: "loader" },
    { when: "Kaeso itself", use: "logo" },
  ],
};
export const examples = [{ id: "vocabulary", title: "Kaeso's own things", fn: "Vocabulary" }];
export const kinds = [
  { name: "Beside a word", says: "a little quieter than the word", fn: "BesideAWord" },
  { name: "Filled", says: "for the page one is on, and nothing else", fn: "FilledIn" },
  { name: "Small", says: "in a small mark, or after a word", fn: "Small" },
  { name: "Large", says: "in a phone's menu, or over an empty list", fn: "Large" },
  { name: "Changing", says: "when what a button does changes with a press", fn: "Changing" },
];
export const conditions = [
  { name: "Alone, with a name of its own", fn: "Alone" },
  { name: "Off, with its button", fn: "Off" },
];

// Kaeso's own things. The Icons page has every icon, to search and to copy.
const ENTRIES = Object.entries(iconMeanings.Kaeso).map(([name, says]) => ({ name: name as IconName, says }));

function Entry({ name, says }: { name: IconName; says: string }) {
  const { copied, copy } = useCopy();
  return (
    <Tooltip content={copied ? "Copied" : says}>
      <button
        type="button"
        onClick={() => void copy(`icons.${name}`)}
        className="flex h-32 min-w-0 items-center gap-8 rounded-item px-8 text-body text-fg transition-control focus-ring hover:bg-fill-1 active:bg-fill-2 coarse:h-44"
      >
        <Icon icon={copied ? icons.check : icons[name]} className="text-fg-secondary" />
        <span className="truncate">{name}</span>
      </button>
    </Tooltip>
  );
}
export function Vocabulary() {
  return (
    <div className="grid w-full grid-cols-2 px-16 sm:grid-cols-3 lg:grid-cols-4">
      {ENTRIES.map((e) => (
        <Entry key={e.name} name={e.name} says={e.says} />
      ))}
    </div>
  );
}
export function BesideAWord() {
  return (
    <span className="inline-flex items-center gap-8 text-body text-fg">
      <Icon icon={icons.limit} className="text-fg-secondary" />
      Limits
    </span>
  );
}
export function FilledIn() {
  return (
    <span className="inline-flex h-32 items-center gap-8 rounded-item bg-fill-2 px-12 text-body font-medium text-fg">
      <Icon icon={icons.limit} filled />
      Limits
    </span>
  );
}
export function Small() {
  return <Tag icon={icons.pdf}>invoice.pdf</Tag>;
}
export function Large() {
  return (
    <span className="inline-flex items-center gap-10 text-body-lg text-fg">
      <Icon icon={icons.limit} size="lg" className="text-fg-secondary" />
      Limits
    </span>
  );
}
export function Changing() {
  const [shown, setShown] = useState(false);
  return <Button icon={shown ? icons.hide : icons.show} aria-label={shown ? "Hide key" : "Show key"} onClick={() => setShown(!shown)} />;
}
export function Alone() {
  return <Icon icon={icons.warning} label="Ends in 3 days" className="text-warning-text" />;
}
export function Off() {
  return (
    <Button leadingIcon={icons.retry} disabled>
      Try again
    </Button>
  );
}

const SIZES = ["xs", "sm", "md", "lg", "xl"] as const;
const SURFACES = [
  { label: "Panel", className: "" },
  { label: "Row hover", className: "bg-fill-1" },
  { label: "Selected row", className: "bg-fill-2" },
  { label: "Card", className: "bg-raised shadow-xs" },
];

export function States() {
  return (
    <>
      <StateMatrix title="Every size, as a line and filled" columns={[...SIZES]}>
        {(["key", "serviceAccount", "evals", "mcpServer", "code"] as const).map((name) => (
          <StateRow key={name} label={name}>
            {SIZES.map((size) => (
              <StateCell key={size} id={`${name}-${size}`} className="gap-12">
                <Icon icon={icons[name]} size={size} />
                <Icon icon={icons[name]} size={size} filled />
              </StateCell>
            ))}
          </StateRow>
        ))}
      </StateMatrix>
      <StateSection title="On every surface it sits on">
        <div className="flex flex-col gap-8">
          {SURFACES.map((surface) => (
            <div key={surface.label} className={`flex h-44 w-400 items-center gap-12 rounded-item px-12 ${surface.className}`}>
              <span className="flex-1 text-small text-fg-secondary">{surface.label}</span>
              <Icon icon={icons.key} />
              <Icon icon={icons.key} className="text-fg-secondary" />
              <Icon icon={icons.key} className="text-fg-tertiary" />
              <Icon icon={icons.warning} className="text-warning-text" />
              <Icon icon={icons.error} className="text-danger-text" />
              <Icon icon={icons.success} className="text-success-text" />
            </div>
          ))}
        </div>
      </StateSection>
      {Object.entries(iconMeanings).map(([group, means]) => (
        <StateSection key={group} title={group}>
          <div className="grid w-full grid-cols-2 gap-x-16 gap-y-4 sm:grid-cols-4">
            {(Object.keys(means) as IconName[]).map((name) => (
              <div key={name} className="flex min-h-32 min-w-0 items-center gap-8 text-small text-fg-secondary">
                <Icon icon={icons[name]} className="shrink-0 text-fg" />
                <Icon icon={icons[name]} filled className="shrink-0 text-fg" />
                <span className="truncate">{name}</span>
              </div>
            ))}
          </div>
        </StateSection>
      ))}
    </>
  );
}
