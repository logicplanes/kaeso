import { useState } from "react";
import { Switch } from "@logicplanes/kaeso-ui";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Switch",
  description: "A pill track and a round thumb that travels in 180ms.",
  group: "Choosing one or some",
  entry: "switch",
  import: "Switch",
  keyboard: [["Space", "Toggles"]],
  a11y: ["Use a switch for settings that apply at once; use a checkbox inside forms that are submitted."],
};
export const examples = [
  { id: "basic", title: "Basic", fn: "Basic" },
  { id: "sizes", title: "Sizes", fn: "Sizes" },
  { id: "saving", title: "Saving a change", fn: "Saving" },
  { id: "reason", title: "Disabled, with the reason", fn: "Reason" },
];
export function Basic() {
  return <Switch label="Send budget alerts" description="Email owners at 80% and 100% of the monthly budget." defaultChecked className="w-400" />;
}
export function Sizes() {
  return (
    <div className="flex items-center gap-16">
      <Switch size="sm" aria-label="Small" defaultChecked />
      <Switch size="md" aria-label="Medium" defaultChecked />
      <Switch size="lg" aria-label="Large" defaultChecked />
    </div>
  );
}
export function Saving() {
  const [on, setOn] = useState(false);
  const [saving, setSaving] = useState<boolean>();
  const save = (next: boolean) => {
    setSaving(next);
    setTimeout(() => {
      setOn(next);
      setSaving(undefined);
    }, 1500);
  };
  return <Switch label="Send budget alerts" description="Saved when it is pressed." checked={on} saving={saving} onCheckedChange={save} className="w-400" />;
}
export function Reason() {
  return (
    <Switch
      label="Require single sign-on"
      description="Members reach the organization only through the identity provider."
      disabled
      disabledReason="Connect an identity provider first"
      className="w-400"
    />
  );
}
export function States() {
  return (
    <>
      <Matrix
        title="Off and on"
        rows={[{ label: "off" }, { label: "on" }]}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Focus", props: { "data-force": "focus" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
          { label: "Loading", props: { loading: true } },
          { label: "Saving on", props: { saving: true } },
          { label: "Saving off", props: { saving: false } },
          { label: "Disabled", props: { disabled: true } },
        ]}
        render={(r, p) => <Switch aria-label={r.label} defaultChecked={r.label === "on"} {...p} />}
      />
      <StateSection title="With labels">
        <div className="flex w-400 flex-col gap-8">
          <Basic />
          <Switch label="Hovering the label" description="The row is the target, so the track answers the pointer." data-force="hover" />
          <Switch label="Saving" description="The track shows a spinner after 300ms." loading defaultChecked />
          <Switch label="Read-only" description="Set by the organization's policy." readOnly defaultChecked />
          <Switch label="Disabled" description="Unavailable on this plan." disabled />
          <Reason />
        </div>
      </StateSection>
      <StateSection title="Sizes">
        <div className="flex flex-col gap-16">
          <Sizes />
          <div className="flex items-center gap-16">
            <Switch size="sm" aria-label="Small, loading" loading />
            <Switch size="md" aria-label="Medium, loading" loading defaultChecked />
            <Switch size="lg" aria-label="Large, loading" loading />
          </div>
        </div>
      </StateSection>
    </>
  );
}
