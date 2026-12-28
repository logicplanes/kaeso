import { Button, Input, TagInput } from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";
import { FIELD_STATES, StateGrid } from "~/lib/state-grid";

const email = (v: string) => /^[^@\s]+@[^@\s]+\.[^@\s]+$/.test(v) || `“${v}” is not an email address.`;
const percent = (v: string) => (/^\d+$/.test(v) && Number(v) >= 1 && Number(v) <= 100) || "A whole percent between 1 and 100.";
const TEAM = ["lin@northwind.example", "tomas@northwind.example"];

export const meta = {
  title: "TagInput",
  description: "Several values one types or pastes, such as email addresses or domains. Each becomes a tag one can change or take out.",
  group: "Fields",
  entry: "input",
  import: "TagInput",
  keyboard: [
    ["Enter , Space", "Makes a tag of what is typed"],
    ["Left Right", "Moves through the tags from the start of the field"],
    ["Enter", "On a tag: turns it back into text in its place"],
    ["Backspace", "Goes to the last tag; pressed again, takes it out"],
    ["Escape", "Lets go of a tag, or brings back the one being changed"],
  ],
  a11y: [
    "The field is one stop for Tab; it says how many tags it holds and how to reach them.",
    "What was added, chosen, changed or taken out is announced through a polite live region.",
    "A tag that isn't accepted stays, marked. It says why under the pointer, and under the field while it is chosen.",
  ],
  instead: [
    { when: "Several out of a list one knows", use: "combobox" },
    { when: "Models or whole providers", use: "model-picker" },
    { when: "One address or one name", use: "input" },
    { when: "Dozens of entries, one below the other", use: "textarea" },
  ],
};
export const examples = [
  { id: "invite", title: "Invite by email", fn: "Invite" },
  { id: "form", title: "In a form", fn: "InAForm" },
];
export function Invite() {
  return (
    <div className="w-440">
      <TagInput
        label="Email addresses"
        description="Paste a list, or type one after the other."
        placeholder="name@example.com"
        inputMode="email"
        defaultValue={[...TEAM, "mira@northwind"]}
        validate={email}
      />
    </div>
  );
}
export function InAForm() {
  return (
    <div className="flex w-400 flex-col gap-16">
      <Input label="Name" defaultValue="Northwind ID" />
      <TagInput
        label="Email domains"
        description="Who has an address there signs in with it."
        placeholder="example.com"
        inputMode="url"
        defaultValue={["northwind.example"]}
      />
      <div className="flex justify-end">
        <Button variant="primary">Connect</Button>
      </div>
    </div>
  );
}
export const kinds = [
  { name: "Checked", says: "as each is added, so a wrong one is seen and can be corrected", fn: "Checked" },
  { name: "Names with spaces", says: "split at commas and line breaks alone", fn: "Named" },
  { name: "Small", says: "beside other small fields", fn: "Small" },
];
export const conditions = [
  { name: "Empty", fn: "Empty" },
  { name: "Longer than the field", fn: "Long" },
  { name: "Off, with the reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
];
export function Checked() {
  return (
    <div className="w-240">
      <TagInput label="Alert at" defaultValue={["50", "80", "0"]} validate={percent} />
    </div>
  );
}
export function Named() {
  return (
    <div className="w-240">
      <TagInput label="Teams" separators={[","]} defaultValue={["Checkout", "Customer support"]} />
    </div>
  );
}
export function Small() {
  return (
    <div className="flex w-240 flex-col gap-16">
      <TagInput label="Stop at" size="sm" defaultValue={["END", "###"]} />
      <Input label="Seed" size="sm" defaultValue="42" />
    </div>
  );
}
export function Empty() {
  return (
    <div className="w-240">
      <TagInput label="Email addresses" placeholder="name@example.com" />
    </div>
  );
}
export function Long() {
  return (
    <div className="w-240">
      <TagInput label="Email addresses" defaultValue={["procurement-approvals-emea@northwind-holdings.example"]} />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-240">
      <TagInput label="Email domains" defaultValue={["northwind.example"]} disabled disabledReason="Set for the whole instance." />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-240">
      <TagInput label="Email domains" defaultValue={["northwind.example"]} readOnly />
    </div>
  );
}

export function States() {
  return (
    <>
      <StateGrid
        title="States"
        kinds={[
          { label: "Empty", id: "empty" },
          { label: "With tags", id: "tags" },
        ]}
        states={FIELD_STATES}
        render={(k, p) => (
          <div className="w-240">
            {k.id === "empty" ? (
              <TagInput aria-label="Invite members" placeholder="name@example.com" {...p} />
            ) : (
              <TagInput aria-label="Invite members" defaultValue={TEAM.slice(0, 1)} {...p} />
            )}
          </div>
        )}
      />
      <StateSection title="Sizes">
        <div className="grid w-560 grid-cols-3 items-start gap-12">
          {(["sm", "md", "xl"] as const).map((size) => (
            <TagInput key={size} size={size} aria-label={`Regions, ${size}`} defaultValue={["eu", "us"]} />
          ))}
          {(["sm", "md", "xl"] as const).map((size) => (
            <TagInput key={size} size={size} aria-label={`No region, ${size}`} placeholder="Add a region" />
          ))}
        </div>
      </StateSection>
      <StateSection title="Wrapping, invalid and long">
        <div className="flex w-400 flex-col gap-16">
          <TagInput aria-label="Wrapping" defaultValue={[...TEAM, "mira@northwind.example", "jon@northwind.example"]} />
          <TagInput label="Invite members" defaultValue={["lin@northwind.example", "not-an-email"]} validate={email} />
          <TagInput aria-label="One long address" defaultValue={["procurement-approvals-emea@northwind-holdings.example"]} />
          <TagInput aria-label="Read only" readOnly defaultValue={[...TEAM, "not-an-email"]} validate={email} />
        </div>
      </StateSection>
      <StateSection title="In a 240px column">
        <div className="w-240">
          <TagInput label="Allowed domains" defaultValue={["northwind.example", "checkout.northwind.example"]} />
        </div>
      </StateSection>
    </>
  );
}
