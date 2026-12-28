import { useState } from "react";
import { Checkbox, CheckboxGroup, Field, Input, Radio, RadioGroup, SettingsGroup } from "@logicplanes/kaeso-ui";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Checkbox",
  description: "Any number out of a few, or one thing to agree to. It counts once the form around it is sent.",
  group: "Choosing one or some",
  entry: "checkbox",
  import: "Checkbox, CheckboxGroup",
  keyboard: [["Space", "Toggles"]],
  a11y: [
    "The words are part of the target: a press on them ticks the box.",
    "In a Field the label names the group, and the description or the error is read once with it, not with every box.",
    "A box for all of a group is read as mixed while only some are ticked.",
    "Off with a reason, a box stays in reach of the keyboard, and the reason is read with it.",
  ],
  instead: [
    { when: "Something that holds from the moment it is pressed", use: "switch" },
    { when: "Only one of them", use: "radio" },
    { when: "Several out of a list one knows", use: "combobox" },
    { when: "Rights, each with what it allows", use: "rights-matrix" },
  ],
};
export const examples = [
  { id: "group", title: "In a field", fn: "Group" },
  { id: "form", title: "In a form", fn: "InAForm" },
  { id: "cards", title: "Beside radios", fn: "Cards" },
];
export function Group() {
  return (
    <div className="w-360 max-w-full">
      <Field label="It can call">
        <CheckboxGroup defaultValue={["models", "tools"]}>
          <Checkbox value="models" label="Models" />
          <Checkbox value="tools" label="Tools" description="Those of the project's MCP portal." />
          <Checkbox value="platform" label="Platform API" description="Manages this project with its owner's rights." />
        </CheckboxGroup>
      </Field>
    </div>
  );
}
export function InAForm() {
  const [reply, setReply] = useState(true);
  return (
    <div className="flex w-360 max-w-full flex-col gap-16">
      <Checkbox label="Kaeso may answer me by email" checked={reply} onCheckedChange={setReply} />
      {reply && <Input label="Answer at" type="email" defaultValue="ada@example.com" />}
      <Checkbox label="Attach technical details" description="The version, how Kaeso runs, and your browser." defaultChecked />
    </div>
  );
}
export function Cards() {
  return (
    <div className="w-480 max-w-full">
      <SettingsGroup aria-label="What the key can call">
        <RadioGroup variant="cards" defaultValue="inference" aria-label="Access">
          <Radio value="inference" label="Inference" description="Calls the model API." />
          <Radio value="platform" label="Platform" description="Calls the Platform API with its owner's rights." />
        </RadioGroup>
        <Checkbox variant="card" label="Tools" description="Also calls the project's tools through its MCP portal, as its owner." />
      </SettingsGroup>
    </div>
  );
}
export const kinds = [
  { name: "On its own", says: "for one thing to agree to", fn: "Alone" },
  { name: "With one for all", says: "that ticks or clears the others", fn: "ForAll" },
  { name: "Cards", says: "for options that need a sentence each", fn: "Plate", wide: true },
];
export const conditions = [
  { name: "One box off, with its reason", fn: "OneOff" },
  { name: "Off, with its reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
  { name: "Wrong", fn: "Wrong" },
];
export function Alone() {
  return <Checkbox label="I stored these codes" defaultChecked />;
}
export function ForAll() {
  const [inputs, setInputs] = useState(["text"]);
  return (
    <CheckboxGroup value={inputs} onValueChange={setInputs} allValues={["text", "image", "pdf"]} aria-label="Inputs">
      <Checkbox parent label="Every input" />
      <div className="flex flex-col ps-28">
        <Checkbox value="text" label="Text" />
        <Checkbox value="image" label="Images" />
        <Checkbox value="pdf" label="PDF" />
      </div>
    </CheckboxGroup>
  );
}
export function Plate() {
  return (
    <div className="w-400 max-w-full">
      <CheckboxGroup variant="cards" defaultValue={["match"]} aria-label="Options">
        <Checkbox value="match" label="Match members by email" description="An event with a member's email address counts for that member." />
        <Checkbox value="content" label="Keep prompts and replies" description="Only what the client sends, and only where the project keeps content." />
      </CheckboxGroup>
    </div>
  );
}
export function OneOff() {
  return (
    <CheckboxGroup defaultValue={["models"]} aria-label="It can call">
      <Checkbox value="models" label="Models" />
      <Checkbox value="platform" label="Platform API" disabled disabledReason="Ask an owner or admin for the right to grant it." />
    </CheckboxGroup>
  );
}
export function Off() {
  return (
    <CheckboxGroup defaultValue={["request"]} aria-label="Checks" disabled disabledReason="The organization sets what is checked.">
      <Checkbox value="request" label="Requests" />
      <Checkbox value="reply" label="Replies" />
    </CheckboxGroup>
  );
}
export function ReadOnly() {
  return (
    <CheckboxGroup defaultValue={["unavailable", "limited"]} aria-label="Falls back when" readOnly>
      <Checkbox value="unavailable" label="Unavailable" />
      <Checkbox value="limited" label="Rate limited" />
      <Checkbox value="unsupported" label="Unsupported" />
    </CheckboxGroup>
  );
}
export function Wrong() {
  return (
    <Field label="Receives" error="Choose at least one.">
      <CheckboxGroup>
        <Checkbox value="budget" label="Budget alerts" />
        <Checkbox value="limit" label="Limit reached" />
      </CheckboxGroup>
    </Field>
  );
}
export function States() {
  return (
    <>
      <Matrix
        title="Box"
        rows={[{ label: "unchecked" }, { label: "checked" }, { label: "indeterminate" }]}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Focus", props: { "data-force": "focus" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
          { label: "Disabled", props: { disabled: true } },
          { label: "Read only", props: { readOnly: true } },
          { label: "Wrong", props: { invalid: true } },
        ]}
        render={(r, p) => <Checkbox aria-label={r.label} defaultChecked={r.label === "checked"} indeterminate={r.label === "indeterminate"} {...p} />}
      />
      <StateSection title="With labels">
        <div className="flex w-400 flex-col gap-8">
          <Checkbox label="Label it production" description="Requests that name no version get it from then on." defaultChecked />
          <Checkbox label="Hovering the label" description="The row is the target, so the box answers the pointer." data-force="hover" />
          <Checkbox label="Store images" description="With the request they came in." disabled disabledReason="Request content is off for the organization." />
          <Checkbox label="Store tool calls" description="With the request they came in." disabled defaultChecked />
          <Checkbox label="Redact secrets" description="Set by the organization's policy." readOnly defaultChecked />
          <Checkbox
            label="A long label that wraps onto a second line keeps its box aligned with the first line of text"
            description="And a description under it."
          />
          <Field error="Accept the data processing terms to create the organization.">
            <Checkbox label="I accept the data processing terms" />
          </Field>
        </div>
      </StateSection>
      <StateSection title="Groups">
        <div className="flex w-400 flex-col gap-24">
          <Group />
          <ForAll />
          <OneOff />
          <Off />
          <ReadOnly />
          <Wrong />
          <CheckboxGroup defaultValue={["a"]} aria-label="Long" className="w-240">
            <Checkbox
              value="a"
              label="Datenschutzgrundverordnungsbeauftragtenbenachrichtigung"
              description="arn:aws:iam::123456789012:role/northwind-labs-production-gateway"
            />
            <Checkbox value="b" label="Keine" />
          </CheckboxGroup>
        </div>
      </StateSection>
      <StateSection title="Cards">
        <div className="flex w-480 flex-col gap-16">
          <CheckboxGroup variant="cards" defaultValue={["content"]} aria-label="What the log keeps">
            <Checkbox value="content" label="Request content" description="Prompts and completions, for 30 days." />
            <Checkbox value="tools" label="Tool calls" description="The row answers the pointer." data-force="hover" />
            <Checkbox value="images" label="Images" description="Focus moves with Tab." data-force="focus" />
            <Checkbox value="audio" label="Audio" description="For 30 days." disabled disabledReason="Not kept on this install." />
            <Checkbox value="files" label="Files" />
          </CheckboxGroup>
          <CheckboxGroup variant="cards" defaultValue={["text"]} aria-label="Inputs" disabled disabledReason="The provider sets what the model reads.">
            <Checkbox value="text" label="Text" />
            <Checkbox value="image" label="Images" />
          </CheckboxGroup>
          <Cards />
          <Checkbox variant="card" label="Tools" description="On its own surface, when there is nothing to group it with." />
        </div>
      </StateSection>
    </>
  );
}
