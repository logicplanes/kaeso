import { useState } from "react";
import { Field, List, RolePicker, TagInput, Toolbar } from "@logicplanes/kaeso-ui";
import { members } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";
import { ORG_ROLES, PROJECT_ROLES } from "~/fixtures/rights";

export const meta = {
  title: "RolePicker",
  description: "What somebody may do: each role with its sentence, the built-in ones before your own, and why one can't be given.",
  group: "Choosing one or some",
  entry: "kaeso",
  import: "RolePicker",
  keyboard: [
    ["Up Down", "Moves between the roles; in the list it chooses too"],
    ["Enter Space", "Opens the field, and chooses in what opened"],
  ],
  a11y: [
    "The list is a radio group and the field a list box: one stop in the tab order either way. Built-in and custom roles are named groups in both.",
    "A role is read with its sentence, and one that can't be given with the reason, which also stands in sight.",
    "In a Field the label names it and the description or the error is read with it. What the chosen role may do is read with the field when it stands under it.",
  ],
  instead: [
    { when: "Choices that aren't roles", use: "radio" },
    { when: "One right at a time", use: "rights-matrix" },
    { when: "Reading what somebody may do", use: "effective-access" },
  ],
};
export const examples = [
  { id: "list", title: "List", fn: "Everyone" },
  { id: "form", title: "In a form", fn: "InAForm" },
  { id: "filter", title: "As a filter", fn: "AsAFilter" },
];
export function Everyone() {
  return (
    <div className="w-480 max-w-full">
      <Field label="Role in the organization">
        <RolePicker roles={ORG_ROLES} defaultValue="developer" />
      </Field>
    </div>
  );
}
export function InAForm() {
  const [role, setRole] = useState("member");
  return (
    <div className="flex w-400 max-w-full flex-col gap-16">
      <TagInput label="Email addresses" defaultValue={["lin@example.com"]} />
      <RolePicker appearance="select" label="Role in the organization" fullWidth withDescription roles={ORG_ROLES} value={role} onValueChange={setRole} />
    </div>
  );
}
export function AsAFilter() {
  const [role, setRole] = useState("all");
  return (
    <div className="flex w-560 max-w-full flex-col gap-12">
      <Toolbar>
        <RolePicker
          appearance="select"
          aria-label="Role"
          size="sm"
          value={role}
          onValueChange={setRole}
          roles={[{ value: "all", label: "Every role", apart: true }, ...ORG_ROLES.map(({ value, label, custom }) => ({ value, label, custom }))]}
        />
      </Toolbar>
      <List
        aria-label="Members"
        items={members
          .filter((m) => role === "all" || m.preset.toLowerCase() === role)
          .map((m) => ({ id: m.id, title: m.name, subtitle: m.email, date: m.preset }))}
        empty="Nobody has this role"
      />
    </div>
  );
}
export const kinds = [
  { name: "A list", says: "where the role is the question", fn: "Listed", wide: true },
  { name: "A field", says: "in a form, with what the role may do", fn: "Compact" },
  { name: "In a bar", says: "to narrow a list to one role", fn: "Small" },
];
export const conditions = [
  { name: "Off, with its reason", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
  { name: "Wrong", fn: "Wrong" },
];
export function Listed() {
  return (
    <div className="w-480 max-w-full">
      <RolePicker aria-label="Role in the project" roles={PROJECT_ROLES} defaultValue="developer" />
    </div>
  );
}
export function Compact() {
  return (
    <div className="w-280 max-w-full">
      <RolePicker appearance="select" label="Role" fullWidth withDescription roles={PROJECT_ROLES} defaultValue="developer" />
    </div>
  );
}
export function Small() {
  return (
    <RolePicker
      appearance="select"
      aria-label="Role"
      size="sm"
      defaultValue="all"
      roles={[{ value: "all", label: "Every role", apart: true }, ...ORG_ROLES.map(({ value, label, custom }) => ({ value, label, custom }))]}
    />
  );
}
export function Off() {
  return (
    <div className="w-280 max-w-full">
      <RolePicker
        appearance="select"
        label="Role"
        fullWidth
        withDescription
        roles={ORG_ROLES}
        value="owner"
        disabled
        disabledReason="An organization keeps at least one owner."
      />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-280 max-w-full">
      <RolePicker appearance="select" label="Role" fullWidth withDescription roles={ORG_ROLES} value="billing" readOnly />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-280 max-w-full">
      <Field label="Role" error="Choose what they may do.">
        <RolePicker appearance="select" fullWidth roles={ORG_ROLES} />
      </Field>
    </div>
  );
}
export function States() {
  return (
    <>
      <StateSection title="Rest, hover, focus, chosen, one that can't be given">
        <div className="w-480 max-w-full">
          <RolePicker
            aria-label="Role in the organization"
            defaultValue="developer"
            roles={ORG_ROLES.map((r) => (r.value === "admin" ? { ...r, "data-force": "hover" } : r.value === "billing" ? { ...r, "data-force": "focus" } : r))}
          />
        </div>
      </StateSection>
      <StateSection title="List: off with a reason, read only, wrong">
        <div className="flex w-480 max-w-full flex-col gap-24">
          <RolePicker aria-label="Role" roles={PROJECT_ROLES} value="viewer" disabled disabledReason="Only their groups make them a member here." />
          <RolePicker aria-label="Role" roles={PROJECT_ROLES} value="viewer" readOnly />
          <Field label="Role" error="Choose what they may do.">
            <RolePicker roles={PROJECT_ROLES} />
          </Field>
        </div>
      </StateSection>
      <StateSection title="Field">
        <div className="flex flex-col gap-24">
          <Compact />
          <Off />
          <ReadOnly />
          <Wrong />
          <Small />
        </div>
      </StateSection>
      <StateSection title="Narrow, and long names">
        <div className="flex w-280 flex-col gap-24">
          <RolePicker
            aria-label="Role"
            defaultValue="long"
            roles={[
              { value: "none", label: "Invite only", description: "Only invited people can join.", apart: true },
              ...PROJECT_ROLES.slice(1),
              { value: "long", label: "Datenschutzgrundverordnungsbeauftragte", description: "Liest das Audit-Log.", custom: true, hint: "2 Rechte" },
              { value: "bare", label: "Ohne Beschreibung", custom: true },
            ]}
          />
          <RolePicker
            appearance="select"
            aria-label="Role"
            fullWidth
            defaultValue="long"
            roles={[{ value: "long", label: "Datenschutzgrundverordnungsbeauftragte im Außendienst", custom: true }]}
          />
        </div>
      </StateSection>
    </>
  );
}
