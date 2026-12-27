import { useState } from "react";
import { Field, Input, Radio, RadioGroup, SourceBadge } from "@logicplanes/kaeso-ui";
import { Matrix, StateSection } from "~/lib/states";

export const meta = {
  title: "Radio",
  description: "One choice out of a few that each need their name, and often a sentence: in a form, or as a question of its own.",
  group: "Choosing one or some",
  entry: "radio",
  import: "Radio, RadioGroup",
  keyboard: [
    ["Up Down", "Moves and chooses"],
    ["Space", "Chooses, where nothing is chosen yet"],
  ],
  a11y: [
    "One stop in the tab order: the arrow keys choose within the group, Tab leaves it.",
    "In a Field the label names the group and the description or the error is read with it; a press on the label leads to the chosen option.",
    "The arrow keys pass over an option that is off; its reason stands in sight. A whole group that is off with a reason is still reached, and the reason is read with it.",
  ],
  instead: [
    { when: "A word each, on one line", use: "segmented" },
    { when: "Many choices, or little room", use: "select" },
    { when: "Something that is on or off", use: "switch" },
    { when: "Several at once", use: "checkbox" },
  ],
};
export const examples = [
  { id: "cards", title: "Cards", fn: "Cards" },
  { id: "form", title: "In a form", fn: "InAForm" },
  { id: "logos", title: "With logos", fn: "WithLogos" },
];
export function Cards() {
  return (
    <div className="w-400 max-w-full">
      <Field label="Format">
        <RadioGroup variant="cards" defaultValue="csv">
          <Radio value="csv" label="CSV" description="Metadata, for spreadsheets." />
          <Radio value="jsonl" label="JSON Lines" description="Metadata, one request per line." />
          <Radio value="content" label="JSON Lines with content" description="Adds the stored request and reply bodies." />
        </RadioGroup>
      </Field>
    </div>
  );
}
export function InAForm() {
  const [kind, setKind] = useState("sso");
  return (
    <div className="flex w-360 max-w-full flex-col gap-16">
      <Input label="Name" defaultValue="Platform team" />
      <Field label="Who sets its members">
        <RadioGroup value={kind} onValueChange={setKind}>
          <Radio value="manual" label="You, by hand" />
          <Radio value="sso" label="Sign-ins" description="From the group claim of your identity provider." />
        </RadioGroup>
      </Field>
      {kind === "sso" && <Input label="Identity provider id" placeholder="platform-team" />}
    </div>
  );
}
export function WithLogos() {
  return (
    <div className="w-400 max-w-full">
      <RadioGroup variant="cards" defaultValue="claude_code" aria-label="What reports to Kaeso?">
        <Radio
          value="claude_code"
          label={<SourceBadge kind="claude_code" withName className="align-top" />}
          description="Every request, its tokens and its tool calls."
        />
        <Radio value="codex" label={<SourceBadge kind="codex" withName className="align-top" />} description="Its log events, set in its config file." />
        <Radio
          value="opentelemetry"
          label={<SourceBadge kind="opentelemetry" withName className="align-top" />}
          description="Any app that exports its model calls."
        />
      </RadioGroup>
    </div>
  );
}
export const kinds = [
  { name: "A list", says: "in a form, beside other fields", fn: "Listed" },
  { name: "On one line", says: "for two or three short words", fn: "OnOneLine" },
  { name: "Cards", says: "for choices that need a sentence each", fn: "Plate", wide: true },
];
export const conditions = [
  { name: "One choice off, with its reason", fn: "OneOff" },
  { name: "Off, with its reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
  { name: "Wrong", fn: "Wrong" },
];
export function Listed() {
  return (
    <RadioGroup defaultValue="30" aria-label="Retention">
      <Radio value="7" label="7 days" />
      <Radio value="30" label="30 days" />
      <Radio value="90" label="90 days" />
    </RadioGroup>
  );
}
export function OnOneLine() {
  return (
    <RadioGroup defaultValue="eu" aria-label="Region" orientation="horizontal">
      <Radio value="eu" label="Europe" />
      <Radio value="us" label="United States" />
    </RadioGroup>
  );
}
export function Plate() {
  return (
    <div className="w-400 max-w-full">
      <RadioGroup variant="cards" defaultValue="http" aria-label="How does it check?">
        <Radio value="http" label="Your service" description="An HTTP service of yours allows, blocks or rewrites each request." />
        <Radio value="rules" label="Built-in rules" description="Kaeso finds secrets and personal data and masks, blocks or counts them." />
      </RadioGroup>
    </div>
  );
}
export function OneOff() {
  return (
    <RadioGroup defaultValue="jsonl" aria-label="Format">
      <Radio value="jsonl" label="JSON Lines" />
      <Radio value="content" label="With content" disabled disabledReason="Ask an owner or admin for the right to see it." />
    </RadioGroup>
  );
}
export function Off() {
  return (
    <RadioGroup defaultValue="eu" aria-label="Region" disabled disabledReason="Set when the project was created.">
      <Radio value="eu" label="Europe" />
      <Radio value="us" label="United States" />
    </RadioGroup>
  );
}
export function ReadOnly() {
  return (
    <RadioGroup defaultValue="block" aria-label="When it fails" readOnly>
      <Radio value="block" label="Refuse the request" />
      <Radio value="allow" label="Let it through" />
    </RadioGroup>
  );
}
export function Wrong() {
  return (
    <Field label="Who sees the secret" error="Choose who sees it.">
      <RadioGroup>
        <Radio value="claim" label="Only the member" />
        <Radio value="direct" label="You, now" />
      </RadioGroup>
    </Field>
  );
}
export function States() {
  return (
    <>
      <Matrix
        title="Circle"
        rows={[{ label: "unselected" }, { label: "selected" }]}
        columns={[
          { label: "Rest", props: {} },
          { label: "Hover", props: { "data-force": "hover" } },
          { label: "Focus", props: { "data-force": "focus" } },
          { label: "Pressed", props: { "data-force": "pressed" } },
          { label: "Disabled", props: { disabled: true } },
          { label: "Read only", props: { readOnly: true } },
          { label: "Wrong", props: { invalid: true } },
        ]}
        render={(r, { readOnly, invalid, ...p }) => (
          <Field invalid={!!invalid}>
            <RadioGroup defaultValue={r.label === "selected" ? "a" : ""} aria-label="Example" readOnly={!!readOnly}>
              <Radio value="a" aria-label="Option" {...p} />
            </RadioGroup>
          </Field>
        )}
      />
      <StateSection title="With labels">
        <div className="flex w-400 flex-col gap-24">
          <RadioGroup defaultValue="30" aria-label="Retention">
            <Radio value="7" label="7 days" description="Enough to debug yesterday's requests." />
            <Radio value="30" label="30 days" description="The default for new projects." />
            <Radio value="90" label="90 days" description="Only on the Business plan." disabled />
            <Radio value="365" label="A year" disabled disabledReason="The organization keeps nothing longer than 90 days." />
          </RadioGroup>
          <RadioGroup defaultValue="eu" aria-label="Region" orientation="horizontal">
            <Radio value="eu" label="Europe" />
            <Radio value="us" label="United States" />
            <Radio value="ap" label="Asia Pacific" data-force="hover" />
          </RadioGroup>
          <Off />
          <ReadOnly />
          <Wrong />
          <RadioGroup defaultValue="a" aria-label="Long" className="w-240">
            <Radio
              value="a"
              label="Datenschutzgrundverordnungsbeauftragtenbenachrichtigung"
              description="arn:aws:iam::123456789012:role/northwind-labs-production-gateway"
            />
            <Radio value="b" label="Keine" />
          </RadioGroup>
        </div>
      </StateSection>
      <StateSection title="Cards">
        <div className="flex w-480 flex-col gap-24">
          <RadioGroup variant="cards" defaultValue="responses" aria-label="OpenAI dialect">
            <Radio value="responses" label="Responses" description="The default. Reasoning and tools work best here." />
            <Radio value="chat" label="Chat Completions" description="For models or proxies that only speak the older API." data-force="hover" />
            <Radio value="anthropic" label="Anthropic Messages" description="Focus moves with the arrow keys." data-force="focus" />
            <Radio value="legacy" label="Completions" description="For very old apps." disabled disabledReason="Retired by the provider." />
            <Radio value="none" label="None" />
          </RadioGroup>
          <RadioGroup variant="cards" defaultValue="header" aria-label="Sign-in" disabled disabledReason="The server is added; change its sign-in on its page.">
            <Radio value="none" label="No sign-in" description="The server answers anyone who has its address." />
            <Radio value="header" label="Header" description="Kaeso sends a header with every call." />
          </RadioGroup>
          <RadioGroup variant="cards" defaultValue="http" aria-label="How it checks" readOnly>
            <Radio value="http" label="Your service" description="An HTTP service of yours." />
            <Radio value="rules" label="Built-in rules" />
          </RadioGroup>
          <Field label="Where it applies" error="Choose where the role applies.">
            <RadioGroup variant="cards">
              <Radio value="project" label="Project role" description="Given to members in a project." />
              <Radio value="org" label="Organization role" description="Given to members of the organization." />
            </RadioGroup>
          </Field>
          <WithLogos />
        </div>
      </StateSection>
    </>
  );
}
