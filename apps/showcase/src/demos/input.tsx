import { useState } from "react";
import { Button, Input, List, Toolbar, icons, type InputSize } from "@logicplanes/kaeso-ui";
import { keys } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";
import { FIELD_STATES, StateGrid } from "~/lib/state-grid";

export const meta = {
  title: "Input",
  description: "One line to type into: a name, an address, a key, a search.",
  group: "Fields",
  entry: "input",
  import: "Input",
  keyboard: [
    ["Tab", "Moves focus in and out"],
    ["Escape", "Clears a search"],
  ],
  a11y: [
    "Pass label and description and the input wraps itself in Field, wiring aria-describedby; invalid sets aria-invalid, and an error shows under the input.",
    "Placeholders are hints, never labels.",
    "Read-only fields stay selectable and focusable.",
    "type=search lets assistive technology announce a search field; its clear button is named “Clear search”, and a shortcut hint hides while the field has focus without moving anything.",
    "A secret or password is masked behind a circle named “Show key” or “Show password”; a revealed key is set in mono, and a password field announces Caps Lock once.",
    "A press anywhere on the field, its icon and unit included, puts the cursor into it, and a finger has 44px whatever the size.",
  ],
  instead: [
    { when: "An amount, a limit or a price", use: "number-input" },
    { when: "More than one line", use: "textarea" },
    { when: "Something out of a list one can search", use: "combobox" },
    { when: "Several names or addresses in one field", use: "tag-input" },
  ],
};
export const examples = [
  { id: "name", title: "Key name", fn: "Name" },
  { id: "bar", title: "In a toolbar", fn: "InABar" },
  { id: "form", title: "In a form", fn: "InAForm" },
  { id: "sign-in", title: "On a sign-in page", fn: "SignIn" },
];
export function Name() {
  return (
    <div className="w-360">
      <Input label="Key name" description="Shown in logs and the audit log." defaultValue="checkout-web" />
    </div>
  );
}
export function InABar() {
  const [query, setQuery] = useState("");
  const rows = keys.filter((key) => key.name.includes(query.trim().toLowerCase())).slice(0, 3);
  return (
    <div className="w-full">
      <Toolbar aria-label="Keys">
        <div className="w-full sm:w-240">
          <Input type="search" size="sm" aria-label="Search keys" placeholder="Name" value={query} onChange={(e) => setQuery(e.target.value)} />
        </div>
      </Toolbar>
      <List aria-label="Keys" items={rows.map(({ id, name }) => ({ id, title: name }))} empty="No key has this name." />
    </div>
  );
}
export function InAForm() {
  return (
    <div className="flex w-360 flex-col gap-16">
      <Input label="Name" defaultValue="Northwind gateway" />
      <Input label="Address" prefix="https://" defaultValue="kaeso example.com" error="Enter an address without spaces, such as kaeso.example.com." />
      <Input label="Note" optional placeholder="What this gateway is for" />
    </div>
  );
}
export function SignIn() {
  return (
    <form className="flex w-360 flex-col gap-16" onSubmit={(e) => e.preventDefault()}>
      <Input type="email" size="xl" label="Email" autoComplete="username" placeholder="owner@example.com" />
      <Input type="password" size="xl" label="Password" />
      <Button type="submit" variant="primary" size="xl" fullWidth>
        Sign in
      </Button>
    </form>
  );
}
export const kinds = [
  { name: "Search", says: "over a list, with a button that empties it", fn: "Search" },
  { name: "Secret", says: "for a key, hidden until one asks to see it", fn: "Secret" },
  { name: "Password", says: "for signing in; it says when Caps Lock is on", fn: "Password" },
];
export const conditions = [
  { name: "Wrong", fn: "Wrong" },
  { name: "Off", fn: "Off" },
  { name: "Read only", fn: "ReadOnly" },
];
export function Search() {
  return (
    <div className="w-240">
      <Input type="search" size="sm" aria-label="Search logs" defaultValue="gpt-6.2-sol" />
    </div>
  );
}
export function Secret() {
  return (
    <div className="w-240">
      <Input secret aria-label="Provider key" defaultValue="sk-ant-api03-Xf7Lq2" />
    </div>
  );
}
export function Password() {
  return (
    <div className="w-240">
      <Input type="password" aria-label="Password" defaultValue="correct horse battery" />
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-240">
      <Input label="Key name" defaultValue="checkout-web" error="Another key has this name." />
    </div>
  );
}
export function Off() {
  return (
    <div className="w-240">
      <Input label="Key name" disabled defaultValue="checkout-web" />
    </div>
  );
}
export function ReadOnly() {
  return (
    <div className="w-240">
      <Input label="Project id" readOnly defaultValue="proj_01J9Z5A" />
    </div>
  );
}
const INPUT_KINDS = [
  { label: "Empty", id: "empty" },
  { label: "Filled", id: "filled" },
];

export function States() {
  return (
    <>
      <StateGrid
        title="States"
        kinds={INPUT_KINDS}
        states={FIELD_STATES}
        render={(k, p) => (
          <div className="w-200">
            <Input aria-label="Key name" placeholder="checkout-web" {...(k.id === "filled" ? { defaultValue: "checkout-web" } : {})} {...p} />
          </div>
        )}
      />
      <StateGrid
        title="Content × states"
        kinds={[
          { label: "Prefix", id: "prefix" },
          { label: "Icon and suffix", id: "suffix" },
        ]}
        states={FIELD_STATES.filter((s) => ["rest", "focus", "disabled", "read-only"].includes(s.id))}
        render={(k, p) => (
          <div className="w-200">
            {k.id === "prefix" ? (
              <Input aria-label="Gateway URL" prefix="https://" defaultValue="kaeso.example.com" {...p} />
            ) : (
              <Input aria-label="Budget" leadingIcon={icons.budget} suffix="USD" align="end" defaultValue="1,200.00" {...p} />
            )}
          </div>
        )}
      />
      <StateSection title="Sizes">
        <div className="flex w-240 flex-col gap-12">
          {(["sm", "md", "lg", "xl"] as InputSize[]).map((s) => (
            <Input key={s} size={s} aria-label={`Size ${s}`} prefix="https://" defaultValue="kaeso.example.com" />
          ))}
        </div>
      </StateSection>
      <StateSection title="Field">
        <div className="flex w-560 flex-col gap-24">
          <Input label="Key name" description="Shown in logs and the audit log." defaultValue="checkout-web" />
          <Input
            label="Monthly budget"
            description="Requests stop once this is spent."
            error="Enter an amount of 0 or more."
            defaultValue="-20"
            suffix="USD"
            align="end"
          />
          <Input label="Description" optional placeholder="What this key is for" />
          <Input label="Rate limit" layout="horizontal" description="Requests per minute for this key." defaultValue="600" suffix="/ min" />
          <Input label="Origin" defaultValue="https://checkout.northwind.example/api/v2/callbacks/payment-confirmation" />
        </div>
      </StateSection>
      <SearchStates />
      <StateSection title="Search in the settings sidebar">
        <SearchSettings />
      </StateSection>
      <MaskedStates />
    </>
  );
}

function SearchSettings() {
  return (
    <div className="w-240">
      <Input type="search" size="md" aria-label="Search settings" placeholder="Rate limit, budget" />
    </div>
  );
}
function SearchStates() {
  return (
    <>
      <StateGrid
        title="Search × states"
        kinds={[
          { label: "Empty, with shortcut", id: "empty" },
          { label: "Filled", id: "filled" },
        ]}
        states={FIELD_STATES.filter((s) => s.id !== "invalid")}
        render={(k, p) => (
          <div className="w-200">
            <Input
              type="search"
              size="sm"
              aria-label="Search logs"
              placeholder="gpt-6.2-sol, req_01…"
              shortcut={["mod", "k"]}
              {...(k.id === "filled" ? { defaultValue: "gpt-6.2-sol" } : {})}
              {...p}
            />
          </div>
        )}
      />
      <StateSection title="Search sizes">
        <div className="flex w-240 flex-col gap-12">
          {(["sm", "md", "lg", "xl"] as const).map((s) => (
            <Input type="search" key={s} size={s} aria-label={`Search, ${s}`} placeholder="gpt-6.2-sol, req_01…" />
          ))}
        </div>
      </StateSection>
    </>
  );
}

function MaskedStates() {
  return (
    <>
      <StateGrid
        title="Secret × states"
        kinds={[
          { label: "Masked", id: "masked" },
          { label: "Revealed", id: "revealed" },
        ]}
        states={FIELD_STATES}
        render={(k, p) => (
          <div className="w-240">
            <Input secret aria-label="Provider key" defaultValue="sk-ant-api03-Xf7Lq2" defaultRevealed={k.id === "revealed"} {...p} />
          </div>
        )}
      />
      <StateSection title="Password, with a description">
        <div className="flex w-320 flex-col gap-16">
          <Input type="password" label="Password" description="At least 12 characters." defaultValue="correct horse" />
          <Input secret label="Provider key" description="Only the last four characters stay visible after saving." placeholder="sk-ant-…" />
        </div>
      </StateSection>
    </>
  );
}
