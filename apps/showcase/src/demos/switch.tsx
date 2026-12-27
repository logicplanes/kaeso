import { useState } from "react";
import { NumberInput, SettingsGroup, SettingsRow, Switch } from "@logicplanes/kaeso-ui";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Switch",
  description: "Turns one thing on or off: a setting that holds from the moment it is pressed, or an option of a form.",
  group: "Choosing one or some",
  entry: "switch",
  import: "Switch",
  keyboard: [["Space", "Toggles"]],
  a11y: [
    "Read as a switch that is on or off, with its label as its name and the sentence under it as its description.",
    "While a change is saved it keeps the focus and says that it is busy; on or off is read once it is set.",
    "Off with a reason, it stays in reach of the keyboard, and the reason is read with it.",
  ],
  instead: [
    { when: "Several of a list, or something to agree to", use: "checkbox" },
    { when: "Two views of the same thing", use: "segmented" },
    { when: "Two ways that both need their name", use: "radio" },
  ],
};
export const examples = [
  { id: "settings", title: "In settings", fn: "Settings" },
  { id: "saving", title: "Saving a change", fn: "Saves" },
  { id: "form", title: "In a form", fn: "InAForm" },
];
export function Settings() {
  const [content, setContent] = useState(true);
  const [media, setMedia] = useState(true);
  return (
    <SettingsGroup className="w-480 max-w-full">
      <SettingsRow
        title="Log request content"
        description={content ? "Prompts and replies are kept for 30 days." : "Only metadata is kept: timing, tokens, cost and errors."}
        control={<Switch aria-label="Log request content" checked={content} onCheckedChange={setContent} />}
      />
      <SettingsRow
        title="Keep media"
        description={content ? "Images, audio and files are kept with them." : "Media is kept only where request content is logged."}
        control={
          <Switch
            aria-label="Keep media"
            checked={content && media}
            disabled={!content}
            disabledReason="Turn on content logging first"
            onCheckedChange={setMedia}
          />
        }
      />
    </SettingsGroup>
  );
}
export function Saves() {
  const [on, setOn] = useState(false);
  const [saving, setSaving] = useState<boolean>();
  const save = (next: boolean) => {
    setSaving(next);
    setTimeout(() => {
      setOn(next);
      setSaving(undefined);
    }, 1500);
  };
  return (
    <SettingsGroup className="w-480 max-w-full">
      <SettingsRow
        title="Require two-factor authentication"
        description="Members without it set it up when they next sign in."
        control={<Switch aria-label="Require two-factor authentication" checked={on} saving={saving} onCheckedChange={save} />}
      />
    </SettingsGroup>
  );
}
export function InAForm() {
  const [hard, setHard] = useState(true);
  return (
    <div className="flex w-360 max-w-full flex-col gap-16">
      <NumberInput label="Amount" prefix="$" defaultValue="90" />
      <Switch
        label="Refuse requests when used up"
        description={hard ? "A hard budget: requests are refused once it is used up." : "Alerts only: requests continue past it."}
        checked={hard}
        onCheckedChange={setHard}
      />
    </div>
  );
}
export const kinds = [
  { name: "With its words", says: "in a form; the whole line can be pressed", fn: "Labelled" },
  { name: "Small", says: "in a bar or over a detail", fn: "Small" },
  { name: "Alone", says: "where the row beside it has the words", fn: "Alone" },
];
export const conditions = [
  { name: "Off, with its reason", fn: "Reason" },
  { name: "Read only", fn: "ReadOnly" },
  { name: "Saving", fn: "Saving" },
  { name: "Wrong", fn: "Wrong" },
];
export function Labelled() {
  return <Switch label="Send budget alerts" description="By email, at 80% and 100%." defaultChecked className="w-280 max-w-full" />;
}
export function Small() {
  return <Switch size="sm" label="Show raw" />;
}
export function Alone() {
  return <Switch aria-label="Allow shared links" defaultChecked />;
}
export function Reason() {
  return <Switch label="Require single sign-on" disabled disabledReason="Connect an identity provider first." className="w-280 max-w-full" />;
}
export function ReadOnly() {
  return <Switch label="Response cache" description="Set by the organization." readOnly defaultChecked className="w-280 max-w-full" />;
}
export function Saving() {
  return <Switch label="Weekly summary" description="Every Monday, by email." saving className="w-280 max-w-full" />;
}
export function Wrong() {
  return <Switch label="Also serves embeddings" error="This server has no /v1/embeddings." defaultChecked className="w-280 max-w-full" />;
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
          { label: "Read only", props: { readOnly: true } },
          { label: "Wrong", props: { error: "Refused" } },
        ]}
        render={(r, p) => <Switch aria-label={r.label} defaultChecked={r.label === "on"} {...p} />}
      />
      <StateSection title="With labels">
        <div className="flex w-400 flex-col gap-8">
          <Labelled />
          <Switch label="Hovering the label" description="The row is the target, so the track answers the pointer." data-force="hover" />
          <Switch label="Loading" description="The track shows a spinner after a moment." loading defaultChecked />
          <ReadOnly />
          <Switch label="Disabled" description="Unavailable on this plan." disabled />
          <Switch
            label="Require single sign-on"
            description="Members reach the organization only through the identity provider."
            disabled
            disabledReason="Connect an identity provider first."
          />
          <Wrong />
          <Switch label="Datenschutzgrundverordnungsbeauftragtenbenachrichtigung für alle Organisationen dieser Installation" className="w-280" />
        </div>
      </StateSection>
      <StateSection title="In settings">
        <Settings />
      </StateSection>
      <StateSection title="Sizes">
        <div className="flex flex-col gap-16">
          <div className="flex items-center gap-16">
            <Switch size="sm" aria-label="Small" defaultChecked />
            <Switch size="md" aria-label="Medium" defaultChecked />
            <Switch size="lg" aria-label="Large" defaultChecked />
          </div>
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
