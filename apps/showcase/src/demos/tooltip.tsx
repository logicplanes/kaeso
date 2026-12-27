import type { ReactNode } from "react";
import { Badge, Button, Text, Tooltip, TooltipSurface, icons } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Tooltip",
  description: "A word or a sentence beside what the pointer rests on: the name of a button without words, a value in full, the reason something is off.",
  group: "Layers",
  entry: "tooltip",
  import: "Tooltip",
  keyboard: [
    ["Tab", "Shows the tooltip of the control that has the focus"],
    ["Escape", "Hides it"],
    ["Enter Space", "Bring back the reason of a control that is off"],
  ],
  a11y: [
    "A finger opens it with a press where a press does nothing else: a badge, a cut text, a control that is off. On a control that is on, the press does what the control is for, so nothing one needs may stand in its tooltip alone.",
    "When it says more than the control's name, it is also the control's accessible description.",
    "Every part that explains itself is a stop for the keyboard: a trigger that isn't a control takes a tabIndex.",
    "A control that is off shows one only with a disabledReason.",
  ],
  instead: [
    { when: "More than a sentence, or something to press in it", use: "popover" },
    { when: "What everybody has to read before filling in a field", use: "field" },
    { when: "What came of an action", use: "toast" },
  ],
};
export const examples = [
  { id: "search", title: "On a button without words", fn: "Search" },
  {
    id: "live",
    title: "By pointer, keyboard and finger",
    fn: "Live",
    description: "Rest the pointer on one of them, go there with the keyboard, or press the last two, which do nothing else.",
  },
];
function Shown({ content, shortcut, children }: { content: string; shortcut?: string[] | string[][]; children: ReactNode }) {
  return (
    <div className="flex flex-col items-center gap-8">
      <TooltipSurface {...(shortcut ? { shortcut } : {})}>{content}</TooltipSurface>
      {children}
    </div>
  );
}
export function Search() {
  return (
    <Shown content="Search" shortcut={["mod", "k"]}>
      <Button icon={icons.search} aria-label="Search" tooltip={false} />
    </Shown>
  );
}
export function Live() {
  return (
    <div className="flex flex-wrap items-center justify-center gap-8">
      <Button size="sm" icon={icons.displayOptions} aria-label="Display options" />
      <Tooltip content="Every row with every column, also those without room here">
        <Button size="sm" leadingIcon={icons.download}>
          Download CSV
        </Button>
      </Tooltip>
      <Button size="sm" disabled disabledReason="Only an administrator can rotate this key.">
        Rotate key
      </Button>
      <Tooltip content="Refuses requests once it is used up.">
        <Badge tabIndex={0}>Hard</Badge>
      </Tooltip>
    </div>
  );
}

export const kinds = [
  { name: "A name", says: "for a button that is only a picture, with its keys where it has some", fn: "Name" },
  { name: "A reason", says: "why something is off, or what a word means", fn: "Reason" },
  { name: "A value in full", says: "where there is room for the short one alone", fn: "Value", wide: true },
];
export const conditions = [
  { name: "On a name that is cut off", fn: "CutOff" },
  { name: "Much too long", fn: "Long" },
];
export function Name() {
  return (
    <Shown content="Go to request logs" shortcut={[["g"], ["l"]]}>
      <Button size="sm" icon={icons.requestLog} aria-label="Request logs" tooltip={false} />
    </Shown>
  );
}
export function Reason() {
  return (
    <Shown content="Only an administrator can rotate this key.">
      <Button size="sm" disabled>
        Rotate key
      </Button>
    </Shown>
  );
}
export function Value() {
  return (
    <Shown content="Per million input / output tokens; cache read $0.10, cache write $1.25">
      <Text tone="secondary" tabular>
        $1 / $5
      </Text>
    </Shown>
  );
}
export function CutOff() {
  return (
    <Shown content="Customer support, Nordic region">
      <span className="block w-160 truncate">Customer support, Nordic region</span>
    </Shown>
  );
}
const REFUSAL =
  "The provider refused the request: its messages are 214,310 tokens long, and this model reads 200,000 at most. The first message holds a file of 180,204 tokens, contract-2026.pdf, which is read again with every turn. Leave the file out once its answer stands in the conversation, send only the pages the question is about, or choose a model that reads more at once. Requests that are too long are refused before they are read, so nothing was charged for this one. The conversation itself is kept as it was: what came before the refused message can still be read and continued, also with another model, and the file can be added to it again later.";
export function Long() {
  return (
    <Shown content={REFUSAL}>
      <Badge tone="danger">Failed</Badge>
    </Shown>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Open in the page">
        <div className="flex items-end gap-24">
          <Name />
          <Reason />
          <Value />
        </div>
      </StateSection>
      <StateSection title="Much too long">
        <Long />
      </StateSection>
      <StateSection title="Open on its control">
        <div className="flex h-160 items-start gap-160 pl-8">
          <Tooltip content="Display options" side="bottom" open>
            <Button size="sm" icon={icons.displayOptions} aria-label="Display options" tooltip={false} />
          </Tooltip>
          <Tooltip content="Only an administrator can rotate this key, or the person who made it." side="bottom" open>
            <Button>Rotate key</Button>
          </Tooltip>
        </div>
      </StateSection>
    </>
  );
}
