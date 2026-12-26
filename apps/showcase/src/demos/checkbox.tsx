import { useState } from "react";
import { Checkbox, CheckboxGroup, Field, Radio, RadioGroup, SettingsGroup } from "@logicplanes/kaeso-ui";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Checkbox",
  description: "An 18px box: raised and ringed, ink when checked, with a check that draws itself.",
  group: "Choosing one or some",
  entry: "checkbox",
  import: "Checkbox, CheckboxGroup",
  keyboard: [["Space", "Toggles"]],
  a11y: ["The whole row is the target: clicking the label toggles it.", "Indeterminate is announced as mixed."],
};
export const examples = [
  { id: "basic", title: "Basic", fn: "Basic" },
  { id: "group", title: "Group", fn: "Group" },
  { id: "cards", title: "Cards", fn: "Cards" },
];
export function Basic() {
  return <Checkbox label="Log request content" description="Prompts and completions are stored for 30 days." defaultChecked />;
}
export function Group() {
  return (
    <CheckboxGroup defaultValue={["text"]} aria-label="Input types">
      <Checkbox value="text" label="Text" />
      <Checkbox value="image" label="Images" />
      <Checkbox value="pdf" label="PDF" />
    </CheckboxGroup>
  );
}
export function Cards() {
  return (
    <div className="w-480">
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
export function States() {
  return (
    <>
      <Matrix
        title="Box"
        rows={[{ label: "unchecked" }, { label: "checked" }, { label: "indeterminate" }, { label: "invalid" }]}
        render={(r, p) => (
          <Checkbox
            aria-label={r.label}
            {...(r.label === "checked" ? { defaultChecked: true } : {})}
            {...(r.label === "indeterminate" ? { indeterminate: true } : {})}
            {...(r.label === "invalid" ? { invalid: true } : {})}
            {...p}
          />
        )}
      />
      <StateSection title="With labels">
        <div className="flex w-400 flex-col gap-8">
          <Checkbox label="Log request content" description="Prompts and completions are stored for 30 days." defaultChecked />
          <Checkbox label="Hovering the label" description="The row is the target, so the box answers the pointer." data-force="hover" />
          <Checkbox label="Store images" description="Unavailable while request content is off." disabled />
          <Checkbox label="Store tool calls" description="Unavailable on this plan." disabled defaultChecked />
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
      <StateSection title="Group with a parent">
        <GroupWithParent />
      </StateSection>
      <StateSection title="Cards">
        <div className="flex w-480 flex-col gap-16">
          <CheckboxGroup variant="cards" defaultValue={["content"]} aria-label="What the log keeps">
            <Checkbox value="content" label="Request content" description="Prompts and completions, for 30 days." />
            <Checkbox value="tools" label="Tool calls" description="The row answers the pointer." data-force="hover" />
            <Checkbox value="images" label="Images" description="Focus moves with Tab." data-force="focus" />
            <Checkbox value="audio" label="Audio" description="Not kept on this install." disabled />
          </CheckboxGroup>
          <SettingsGroup aria-label="What the key can call">
            <RadioGroup variant="cards" defaultValue="inference" aria-label="Access">
              <Radio value="inference" label="Inference" description="Calls the model API." />
              <Radio value="platform" label="Platform" description="Calls the Platform API with its owner's rights." />
            </RadioGroup>
            <Checkbox variant="card" label="Tools" description="Also calls the project's tools through its MCP portal, as its owner." defaultChecked />
          </SettingsGroup>
          <Checkbox variant="card" label="Tools" description="On its own surface, when there is nothing to group it with." />
        </div>
      </StateSection>
    </>
  );
}

function GroupWithParent() {
  const all = ["text", "image", "pdf"];
  const [value, setValue] = useState(["text"]);
  return (
    <CheckboxGroup value={value} onValueChange={setValue} allValues={all} aria-label="Input types">
      <Checkbox parent label="All input types" />
      <div className="flex flex-col pl-28">
        <Checkbox value="text" label="Text" />
        <Checkbox value="image" label="Images" />
        <Checkbox value="pdf" label="PDF" />
      </div>
    </CheckboxGroup>
  );
}
