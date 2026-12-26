import { CodeBlock, Collapsible, Input, Select, Switch, Text } from "@logicplanes/kaeso-ui";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "Collapsible",
  description:
    "Keeps what few people need out of sight until they ask for it: the options of a form, the details of an entry. Closed it is one line that says what is inside; open, one soft surface holds the title and its content together.",
  group: "Components",
  entry: "collapsible",
  import: "Collapsible",
  keyboard: [["Enter Space", "Opens and closes, at once"]],
  a11y: [
    "The title is a button with aria-expanded; its content follows it in the reading order. The whole line is the button, 44px tall for a finger.",
    "Closed content isn't read and can't be reached with Tab, but the browser's search finds it and opens it (hidden=until-found). keepMounted={false} takes it out of the page.",
    "A field that is refused while it is closed opens it. Closed again, its line says so in place of the hint.",
    "When it closes around the focus, the focus goes to its title.",
  ],
  dos: [
    "Say in hint what is inside or chosen, so people know without opening it.",
    "Set flush in a form, so its title and its fields stand on the form's edges.",
    "Put several under each other with 4px between them.",
  ],
  donts: ["Don't hide what everyone needs, or what a person must see before they decide."],
};
export const examples = [
  { id: "basic", title: "Collapsible", fn: "Basic" },
  { id: "form", title: "In a form", description: "Its title and its fields stand on the edges of the fields around it.", fn: "InForm" },
  { id: "details", title: "Text and code", description: "Text and code stand under the title.", fn: "Details" },
];
export function Basic() {
  return (
    <div className="flex w-400 max-w-full flex-col gap-4">
      <Collapsible title="Models and limits" hint="2 settings" defaultOpen>
        <div className="flex flex-col gap-16">
          <Select
            label="Models"
            fullWidth
            defaultValue="all"
            options={[
              { value: "all", label: "All models" },
              { value: "chosen", label: "Only chosen models" },
            ]}
          />
          <Input label="Monthly budget" prefix="$" defaultValue="90.00" />
          <Switch label="Stop at the budget" description="Otherwise it only warns." defaultChecked />
        </div>
      </Collapsible>
      <Collapsible title="Retries" hint="3 tries">
        <Text as="p" variant="small" tone="secondary">
          A request that fails with 429 or 5xx is sent again with the next provider key, up to three times.
        </Text>
      </Collapsible>
      <Collapsible title="Logging" hint="30 days">
        <Text as="p" variant="small" tone="secondary">
          Requests and responses are kept for 30 days, then only their figures.
        </Text>
      </Collapsible>
    </div>
  );
}
export function InForm() {
  return (
    <div className="flex w-360 max-w-full flex-col gap-16 px-12">
      <Input label="Name" defaultValue="checkout-web" />
      <Collapsible title="More options" hint="Alerts at 80%" flush defaultOpen>
        <div className="flex flex-col gap-16">
          <Input label="Alert at" suffix="%" defaultValue="80" />
          <Input label="Reset at" defaultValue="00:00" />
        </div>
      </Collapsible>
      <Switch label="Log bodies" description="Requests and responses are kept." />
    </div>
  );
}
export function Details() {
  return (
    <div className="w-400 max-w-full">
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
      <StateSection title="A title that wraps, a hint that gives way, a field to correct">
        <div className="flex w-320 flex-col gap-4">
          <Collapsible title="Timeouts, retries and headers for every provider" hint="6 settings" defaultOpen>
            <Text as="p" variant="small" tone="secondary">
              A request waits 60 seconds for its first token.
            </Text>
          </Collapsible>
          <Collapsible title="Alerts" hint="At 50%, 80% and 95% of the budget, by email">
            Project admins
          </Collapsible>
          <Collapsible title="More options" hint="1 setting" open={false}>
            <Input label="Alert at" error="Write a number" />
          </Collapsible>
        </div>
      </StateSection>
    </>
  );
}
