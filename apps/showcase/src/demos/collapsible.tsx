import { useState } from "react";
import { CodeBlock, Collapsible, Input, NumberInput, RankList, Select, Switch, Text } from "@logicplanes/kaeso-ui";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "Collapsible",
  description: "Keeps what few people need out of sight until they ask for it, such as the further options of a form or the details of an entry.",
  group: "Structure",
  entry: "collapsible",
  import: "Collapsible",
  keyboard: [["Enter Space", "Opens and closes, at once"]],
  a11y: [
    "The title is a button with aria-expanded; its content follows it in the reading order. The whole line is the button, 44px tall for a finger.",
    "Closed content isn't read and can't be reached with Tab, but the browser's search finds it and opens it (hidden=until-found). keepMounted={false} takes it out of the page.",
    "A field that is refused while it is closed opens it. Closed again, its line says so in place of the hint.",
    "When it closes around the focus, the focus goes to its title.",
  ],
  instead: [
    { when: "What everyone needs, or what a person must see before they decide", use: "section" },
    { when: "Views of one thing, of which one shows at a time", use: "tabs" },
    { when: "All there is to know about a row of a list", use: "sheet" },
    { when: "A few settings behind a button in a bar", use: "popover" },
  ],
  dos: [
    "Say in hint what is inside or chosen, so people know without opening it.",
    "Set flush in a form, so its title and its fields stand on the form's edges.",
    "Put several under each other with 4px between them.",
  ],
};
export const examples = [
  { id: "form", title: "Further options of a form", fn: "NewKey" },
  { id: "several", title: "Several under each other", fn: "Several" },
  { id: "list", title: "With a list inside", description: "The list's words stand under the title, its figures under the hint.", fn: "WithList" },
];
export const kinds = [
  { name: "On its own", says: "for the details of an entry", fn: "Details" },
  { name: "In a form", says: "on the edges of the fields around it", fn: "InForm" },
  { name: "Within another", says: "on the surface that is there already", fn: "Nested" },
];
export const conditions = [
  { name: "A field inside is wrong", fn: "Refused" },
  { name: "A title of two lines", fn: "LongTitle" },
  { name: "A hint without room", fn: "LongHint" },
];

export function NewKey() {
  const [models, setModels] = useState("all");
  const [budget, setBudget] = useState("90");
  return (
    <div className="flex w-400 max-w-full flex-col gap-16 px-12">
      <Input label="Name" defaultValue="checkout-web" />
      <Select
        label="Expires"
        fullWidth
        defaultValue="90"
        options={[
          { value: "30", label: "In 30 days" },
          { value: "90", label: "In 90 days" },
          { value: "never", label: "Never" },
        ]}
      />
      <Collapsible
        title="Models and limits"
        hint={`${models === "all" ? "All models" : "2 models"} · ${budget ? `$${budget} a month` : "no limit"}`}
        flush
        defaultOpen
      >
        <div className="flex flex-col gap-16">
          <Select
            label="Models"
            fullWidth
            value={models}
            onValueChange={setModels}
            options={[
              { value: "all", label: "All models" },
              { value: "chosen", label: "Claude Opus 5.6 and GPT-6.2 Sol" },
            ]}
          />
          <NumberInput label="Monthly budget" prefix="$" hideStepper align="start" value={budget} onValueChange={setBudget} />
          <Switch label="Refuse requests when used up" description="Otherwise it only warns." defaultChecked />
        </div>
      </Collapsible>
    </div>
  );
}
export function Several() {
  return (
    <div className="flex w-400 max-w-full flex-col gap-4">
      <Collapsible title="Retries" hint="3 tries">
        <Text as="p" variant="small" tone="secondary">
          A request that fails with 429 or 5xx is sent again with the next provider key, up to three times.
        </Text>
      </Collapsible>
      <Collapsible title="Request logs" hint="30 days" defaultOpen>
        <Text as="p" variant="small" tone="secondary">
          Requests and responses are kept for 30 days, then only their figures.
        </Text>
      </Collapsible>
      <Collapsible title="Alerts" hint="At 80%">
        <Text as="p" variant="small" tone="secondary">
          Owners and admins get an email once 80% of a budget is used.
        </Text>
      </Collapsible>
    </div>
  );
}
export function WithList() {
  return (
    <div className="w-560 max-w-full">
      <Collapsible title="Most common errors" hint="Last 30 days" defaultOpen>
        <RankList
          aria-label="Most common errors"
          onOpen={() => {}}
          items={[
            { id: "closed", label: "The app closed the connection", secondary: "499", value: "187", share: 187 },
            { id: "overloaded", label: "Overloaded", secondary: "529", value: "108", share: 108 },
            { id: "rate", label: "Rate limit reached", secondary: "429", value: "71", share: 71 },
          ]}
        />
      </Collapsible>
    </div>
  );
}
export function Details() {
  return (
    <div className="w-320 max-w-full">
      <Collapsible title="What's sent" hint="3 fields" defaultOpen>
        <div className="flex flex-col gap-8">
          <Text as="p" variant="small" tone="secondary">
            Nothing else: no logs, keys, prompts or names.
          </Text>
          <CodeBlock lang="json" wrap code={'{\n  "message": "The list jumps",\n  "rating": 4,\n  "language": "en"\n}'} />
        </div>
      </Collapsible>
    </div>
  );
}
export function InForm() {
  return (
    <div className="flex w-320 max-w-full flex-col gap-16 px-12">
      <Input label="Title" defaultValue="October spend" />
      <Collapsible title="More options" hint="Always the last 30 days" flush>
        <Input label="Ends on" defaultValue="31 October 2026" />
      </Collapsible>
      <Switch label="Show what it cost" defaultChecked />
    </div>
  );
}
export function Nested() {
  return (
    <div className="w-320 max-w-full">
      <Collapsible title="Limit" hint="$90 a month" defaultOpen>
        <div className="flex flex-col gap-16">
          <Input label="Amount" prefix="$" defaultValue="90" />
          <Collapsible title="More options" hint="Alerts at 80%" flush defaultOpen>
            <Input label="Alert at" suffix="%" defaultValue="80" />
          </Collapsible>
        </div>
      </Collapsible>
    </div>
  );
}
export function Refused() {
  return (
    <div className="w-320 max-w-full">
      <Collapsible title="More options" hint="Alerts at 80%" open={false}>
        <Input label="Alert at" error="Write a number" />
      </Collapsible>
    </div>
  );
}
export function LongTitle() {
  return (
    <div className="w-320 max-w-full">
      <Collapsible title="Timeouts, retries and headers for every provider" hint="6 settings">
        <Text as="p" variant="small" tone="secondary">
          A request waits 60 seconds for its first token.
        </Text>
      </Collapsible>
    </div>
  );
}
export function LongHint() {
  return (
    <div className="w-320 max-w-full">
      <Collapsible title="Alerts" hint="At 50%, 80% and 95% of the budget, by email">
        <Text as="p" variant="small" tone="secondary">
          Owners and admins get them.
        </Text>
      </Collapsible>
    </div>
  );
}
const ROW = ["Rest", "Hover", "Pressed", "Focus"];
const FORCE = [undefined, "hover", "pressed", "focus"] as const;

function Forced({ force, open }: { force: (typeof FORCE)[number]; open?: boolean }) {
  return (
    <div
      className="w-240"
      ref={(el) => {
        if (force) el?.querySelector("button")?.setAttribute("data-force", force);
      }}
    >
      <Collapsible title="Retries" hint="3 tries" defaultOpen={open}>
        <Text as="p" variant="small" tone="secondary">
          Sent again with the next key.
        </Text>
      </Collapsible>
    </div>
  );
}

export function States() {
  return (
    <>
      <StateMatrix title="Collapsible" columns={["Closed", "Open"]}>
        {FORCE.map((f, i) => (
          <StateRow key={i} label={ROW[i]!}>
            <StateCell id={`closed-${f ?? "rest"}`} className="items-start">
              <Forced force={f} />
            </StateCell>
            <StateCell id={`open-${f ?? "rest"}`} className="items-start">
              <Forced force={f} open />
            </StateCell>
          </StateRow>
        ))}
      </StateMatrix>
      <StateSection title="Too long, too narrow, a field to correct, one within another">
        <div className="flex w-320 flex-col items-start gap-12">
          <LongTitle />
          <LongHint />
          <Refused />
          <div className="w-160">
            <Collapsible title="Modelle und Limits" hint="Alle Modelle" defaultOpen>
              Budget
            </Collapsible>
          </div>
          <div className="w-160">
            <Collapsible title="模型和限额" hint="全部模型">
              预算
            </Collapsible>
          </div>
          <Nested />
          <Details />
        </div>
      </StateSection>
    </>
  );
}
