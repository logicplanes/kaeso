import { useState } from "react";
import {
  Button,
  Checkbox,
  CheckboxGroup,
  Combobox,
  DatePicker,
  Field,
  Fieldset,
  Input,
  NumberInput,
  Radio,
  RadioGroup,
  Select,
  Switch,
  Textarea,
} from "@logicplanes/kaeso-ui";
import { StateSection } from "~/lib/states";

export const meta = {
  title: "Field",
  description: "What a control is called, the sentence that helps with it, and the one that says what is wrong.",
  group: "Fields",
  entry: "field",
  import: "Field, Fieldset",
  a11y: [
    "The label names the control, and help and error are read out with it.",
    "When a form is refused, the first field that is wrong takes the focus and its error is read. Whoever went on typing meanwhile is left alone.",
    "An error that comes or goes leaves the control, its cursor and what can be undone as they are.",
    "Optional fields are marked, not required ones.",
    "A Fieldset's heading is read out with each field in it.",
  ],
  instead: [
    { when: "A setting that is saved as soon as it is changed", use: "settings-group" },
    { when: "Something that is on or off, which brings its own label", use: "switch" },
    { when: "Facts one only reads", use: "key-value" },
  ],
};
export const examples = [
  { id: "form", title: "Create key", fn: "CreateKey" },
  { id: "refused", title: "A form that is refused", fn: "Refused" },
  { id: "groups", title: "Fields under headings", fn: "Groups" },
];
const lasts = [
  { value: "never", label: "Never" },
  { value: "30", label: "In 30 days" },
  { value: "90", label: "In 90 days" },
];
export function CreateKey() {
  return (
    <div className="flex w-400 max-w-full flex-col gap-16">
      <Input label="Name" defaultValue="checkout-web" description="Shown in request logs and alerts." />
      <Field label="It can call">
        <CheckboxGroup aria-label="It can call" defaultValue={["models"]}>
          <Checkbox value="models" label="Models" />
          <Checkbox value="tools" label="Tools" description="Those of the project's MCP portal." />
        </CheckboxGroup>
      </Field>
      <NumberInput label="Monthly budget" prefix="$" hideStepper defaultValue="-20" error="Enter an amount of 0 or more." />
      <Select label="Expires" fullWidth options={lasts} defaultValue="90" />
      <Input label="Note" optional placeholder="What this key is for" />
    </div>
  );
}
export function Refused() {
  const [name, setName] = useState("checkout-web");
  const [taken, setTaken] = useState("");
  return (
    <form
      className="flex w-400 max-w-full flex-col gap-16"
      onSubmit={(e) => {
        e.preventDefault();
        setTaken(name.trim());
      }}
    >
      <Input
        label="Name"
        value={name}
        onChange={(e) => {
          setName(e.target.value);
          setTaken("");
        }}
        error={taken === "checkout-web" ? "Another key has this name. Choose a different one." : undefined}
      />
      <Select label="Expires" fullWidth options={lasts} defaultValue="90" />
      <div className="flex justify-end">
        <Button type="submit" variant="primary">
          Create key
        </Button>
      </div>
    </form>
  );
}
export function Groups() {
  return (
    <div className="flex w-400 max-w-full flex-col gap-32">
      <Fieldset legend="New key" description="Applications use this key to call the gateway.">
        <Input label="Name" defaultValue="checkout-web" />
        <Select label="Expires" fullWidth options={lasts} defaultValue="90" />
      </Fieldset>
      <Fieldset legend="Limits">
        <NumberInput label="Monthly budget" prefix="$" hideStepper optional defaultValue="250" />
        <NumberInput label="Requests per minute" optional hideStepper integer align="start" defaultValue="600" />
      </Fieldset>
    </div>
  );
}
export const kinds = [
  { name: "With help", says: "for what the label can't say", fn: "Help" },
  { name: "Optional", says: "for what may stay empty; all others have to be filled in", fn: "MayStayEmpty" },
  { name: "Around a group", says: "so that one label names all its choices", fn: "Choices" },
  { name: "Label beside it", says: "on a wide page with many short fields", fn: "Beside", wide: true },
];
export const conditions = [
  { name: "Wrong", fn: "Wrong" },
  { name: "Off", fn: "Off" },
  { name: "Too long", fn: "TooLong" },
];
export function Help() {
  return (
    <div className="w-240">
      <Input label="Name" defaultValue="checkout-web" description="Shown in request logs and alerts." />
    </div>
  );
}
export function MayStayEmpty() {
  return (
    <div className="w-240">
      <Input label="Note" optional placeholder="What this key is for" />
    </div>
  );
}
export function Choices() {
  return (
    <Field label="Who sees the secret" className="w-240">
      <RadioGroup aria-label="Who sees the secret" defaultValue="member">
        <Radio value="member" label="Only the member" />
        <Radio value="you" label="You, now" />
      </RadioGroup>
    </Field>
  );
}
export function Beside() {
  return (
    <div className="flex w-640 max-w-full flex-col gap-16">
      <Input label="Name" layout="horizontal" defaultValue="checkout-web" />
      <Input label="Owner" layout="horizontal" optional placeholder="ada@example.com" description="Gets an email before the key expires." />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-240">
      <Input label="Name" defaultValue="Checkout web" description="Lowercase letters, digits and hyphens." error="Take out the space." />
    </div>
  );
}
export function Off() {
  return (
    <Field label="Rate limit" description="Set by your organization." disabled className="w-240">
      <Input defaultValue="600" suffix="/ min" />
    </Field>
  );
}
export function TooLong() {
  return (
    <div className="w-240">
      <Input
        label="Where the provider sends people back to"
        optional
        defaultValue="https://kaeso.example.com/sso"
        error="https://login.example.com/realms/northwind/protocol/openid-connect doesn't know this address."
      />
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Vertical, with every part">
        <div className="flex w-400 flex-col gap-24">
          <Groups />
          <CreateKey />
          <Field label="Rate limit" description="Set by your organization." optional disabled>
            <Input defaultValue="600" suffix="/ min" />
          </Field>
        </div>
      </StateSection>
      <StateSection title="Off as a whole">
        <Field label="Everything in it" disabled className="w-400">
          <Input aria-label="Name" defaultValue="checkout-web" />
          <Select aria-label="Expires" fullWidth options={lasts} defaultValue="90" />
          <Combobox aria-label="Owner" options={[{ value: "ada", label: "Ada Okafor" }]} defaultValue="ada" />
          <DatePicker aria-label="Ends" fullWidth defaultValue={new Date(2027, 0, 14)} />
          <Textarea aria-label="Note" rows={2} defaultValue="For the web shop." />
        </Field>
      </StateSection>
      <StateSection title="Horizontal: the label sits on the control's text line">
        <div className="flex w-640 flex-col gap-24">
          {(["sm", "md", "lg", "xl"] as const).map((s) => (
            <Field key={s} label={`Name (${s})`} layout="horizontal">
              <Input size={s} defaultValue="checkout-web" />
            </Field>
          ))}
          <Field label="System prompt" layout="horizontal" description="Sent before every message.">
            <Textarea defaultValue="You help customers finish checkout." />
          </Field>
          <Field label="Monthly budget" layout="horizontal" error="Enter an amount of 0 or more.">
            <Input defaultValue="-20" suffix="USD" align="end" />
          </Field>
        </div>
      </StateSection>
      <StateSection title="Long labels in German">
        <div className="flex w-640 flex-col gap-24">
          <Field label="Höchstbetrag pro Monat für alle Schlüssel dieses Projekts" layout="horizontal" optional description="Anfragen werden danach abgelehnt.">
            <Input defaultValue="1.250,00" suffix="EUR" align="end" />
          </Field>
          <div className="w-240">
            <Field label="Weiterleitungsadresse für Benachrichtigungen" optional>
              <Input placeholder="ops@northwind.example" />
            </Field>
          </div>
        </div>
      </StateSection>
      <StateSection title="Beside a switch">
        <Switch
          label="Require two-step verification"
          description="Members without it are asked to set it up at their next sign-in."
          defaultChecked
          className="w-400"
        />
      </StateSection>
    </>
  );
}
