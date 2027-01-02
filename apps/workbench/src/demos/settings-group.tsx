import { useRef, useState } from "react";
import {
  Button,
  Combobox,
  CopyButton,
  Field,
  Input,
  Section,
  Select,
  SettingsGroup,
  SettingsPanel,
  SettingsRow,
  Switch,
  Text,
  Textarea,
  icons,
  type ComboboxOption,
} from "@logicplanes/kaeso-ui";
import { StateCell, StateMatrix, StateRow, StateSection } from "~/lib/states";

export const meta = {
  title: "SettingsGroup",
  description: "Settings that belong together, in one card: what each one does, and at the row's end what changes it.",
  group: "Rows and tables",
  entry: "settings",
  import: "SettingsGroup, SettingsPanel, SettingsRow",
  variants: "SETTINGS",
  a11y: [
    "A control in a row needs a name of its own: the row's title as its aria-label. The row's description is read with it.",
    "A row that leads on is one link, and all of it can be pressed.",
  ],
  instead: [
    { when: "Facts nobody changes here", use: "key-value" },
    { when: "Things people add and remove, such as keys or members", use: "list" },
    { when: "Fields that are saved together, with one button", use: "field" },
    { when: "One choice whose options need a sentence each", use: "radio" },
  ],
};
export const examples = [
  { id: "preferences", title: "Settings of an organization", fn: "Preferences" },
  { id: "narrow", title: "On a phone", fn: "Narrow" },
  { id: "typing", title: "Found by typing", fn: "ByTyping" },
];
export const kinds = [
  { name: "On or off", says: "with a switch", fn: "OnOff", wide: true },
  { name: "One of several", says: "with a list to choose from; all in one width", fn: "Choices", wide: true },
  { name: "To type", says: "with a field; Save comes beside it", fn: "Typed", wide: true },
  { name: "To do", says: "with a button at the end; in red where something is lost", fn: "Actions", wide: true },
  { name: "Only to read", says: "as plain text, without a frame around it", fn: "Facts", wide: true },
  { name: "To open", says: "all of the row leads to a page of its own", fn: "Navigation", wide: true },
  { name: "Opened in place", says: "for what needs the whole width", fn: "Opened", wide: true },
];
export const conditions = [
  { name: "Off, and why", fn: "Off", wide: true },
  { name: "Wrong", fn: "Wrong", wide: true },
  { name: "Being saved", fn: "Saving", wide: true },
  { name: "Nothing there yet", fn: "Nothing", wide: true },
  { name: "Long words", fn: "Long", wide: true },
];

const everyZone: ComboboxOption[] = [
  ["UTC", "GMT+0"],
  ["America/Los_Angeles", "GMT-7"],
  ["America/New_York", "GMT-4"],
  ["America/Sao_Paulo", "GMT-3"],
  ["Asia/Kolkata", "GMT+5:30"],
  ["Asia/Shanghai", "GMT+8"],
  ["Asia/Tokyo", "GMT+9"],
  ["Australia/Sydney", "GMT+11"],
  ["Europe/Berlin", "GMT+2"],
  ["Europe/London", "GMT+1"],
  ["Europe/Zurich", "GMT+2"],
].map(([zone = "", offset]) => ({ value: zone, label: zone, meta: offset }));

const currencies = [
  { value: "USD", label: "USD" },
  { value: "EUR", label: "EUR" },
];
const zones = [
  { value: "utc", label: "UTC" },
  { value: "berlin", label: "Berlin" },
];
const times = [
  { value: "now", label: "Now" },
  { value: "daily", label: "Daily" },
  { value: "off", label: "Off" },
];

export function Preferences() {
  return (
    <div className="w-full max-w-640">
      <Section spacing="settings" className="first:mt-0" title="Currency and time zone">
        <SettingsGroup aria-label="Currency and time zone">
          <SettingsRow
            title="Currency"
            description="Spend, prices and budgets show in it."
            control={<Select size="sm" aria-label="Currency" options={currencies} defaultValue="USD" />}
          />
          <SettingsRow
            title="Time zone for limits"
            description="Daily, weekly and monthly limits start over in it."
            control={<Select size="sm" aria-label="Time zone for limits" options={zones} defaultValue="utc" />}
          />
        </SettingsGroup>
      </Section>
      <Section spacing="settings" title="Content logging">
        <SettingsGroup aria-label="Content logging">
          <SettingsRow
            title="Log request content"
            description="Keeps request and reply bodies; projects may turn it off."
            control={<Switch aria-label="Log request content" defaultChecked />}
          />
          <SettingsRow title="Keep media" description="Keeps images, audio and files." control={<Switch aria-label="Keep media" />} />
        </SettingsGroup>
      </Section>
    </div>
  );
}
export function OnOff() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow
          title="Response cache"
          description="Answers repeated requests from storage."
          control={<Switch aria-label="Response cache" defaultChecked />}
        />
      </SettingsGroup>
    </div>
  );
}
export function Choices() {
  return (
    <div className="flex w-full max-w-640 flex-col gap-16">
      <SettingsGroup>
        <SettingsRow
          title="Retries"
          description="After a dropped connection or an overload."
          control={
            <Select
              size="sm"
              aria-label="Retries"
              options={[
                { value: "0", label: "Never" },
                { value: "2", label: "Twice" },
              ]}
              defaultValue="2"
            />
          }
        />
      </SettingsGroup>
      <SettingsGroup fields="narrow">
        <SettingsRow
          title="Budget alerts"
          description="When a budget crosses a threshold."
          control={<Select size="sm" aria-label="Budget alerts" options={times} defaultValue="now" />}
        />
        <SettingsRow
          title="Limit reached"
          description="When a limit starts to refuse requests."
          control={<Select size="sm" aria-label="Limit reached" options={times} defaultValue="daily" />}
        />
      </SettingsGroup>
    </div>
  );
}
export function Typed() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow
          title="Name"
          control={
            <div className="flex w-full items-center gap-8">
              <Button size="sm">Save</Button>
              <div className="min-w-0 flex-1 sm:w-240">
                <Input aria-label="Name" size="sm" defaultValue="Northwind Labs" />
              </div>
            </div>
          }
        />
      </SettingsGroup>
    </div>
  );
}
export function Actions() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow
          title="Password"
          description="Changing it signs out your other sessions."
          control={
            <Button size="sm" aria-label="Change password">
              Change
            </Button>
          }
        />
        <SettingsRow
          title="Delete organization"
          description="Keys stop at once; it can be restored for 7 days."
          control={
            <Button size="sm" variant="danger-secondary" aria-label="Delete organization">
              Delete
            </Button>
          }
        />
      </SettingsGroup>
    </div>
  );
}
export function Facts() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow title="Created" value="19 Jul 2026" />
        <SettingsRow title="Automatic sync" description="Set in the gateway's configuration." value="On" />
      </SettingsGroup>
    </div>
  );
}
export function Navigation() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow icon={icons.members} title="Members" description="Who can use this organization." value="5 members" href="#" />
        <SettingsRow icon={icons.security} title="Security" description="Single sign-on, two-step verification and key lifetime." href="#" />
      </SettingsGroup>
    </div>
  );
}
export function Opened() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow title="Allowed networks" description="API keys work only from these addresses.">
          <Textarea aria-label="Allowed networks" rows={2} defaultValue={"192.0.2.0/24\n198.51.100.7"} />
        </SettingsRow>
      </SettingsGroup>
    </div>
  );
}
export function Off() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow
          title="Stored responses"
          description="Off for the organization; it can't be turned on here."
          control={<Switch aria-label="Stored responses" disabled />}
        />
      </SettingsGroup>
    </div>
  );
}
export function Wrong() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow
          title="Name"
          control={
            <div className="w-full sm:w-240">
              <Field error="Another project has this name.">
                <Input aria-label="Name" size="sm" defaultValue="Support triage" />
              </Field>
            </div>
          }
        />
      </SettingsGroup>
    </div>
  );
}
export function Saving() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow title="Keep media" description="Keeps images, audio and files." control={<Switch aria-label="Keep media" saving />} />
      </SettingsGroup>
    </div>
  );
}
export function Nothing() {
  return (
    <div className="w-full max-w-640">
      <SettingsGroup>
        <SettingsRow
          title={
            <Text tone="secondary" weight="regular">
              No guardrails; requests go to models unchecked.
            </Text>
          }
          control={<Button size="sm">Choose</Button>}
        />
      </SettingsGroup>
    </div>
  );
}
export function Long() {
  return (
    <div className="w-360 max-w-full">
      <SettingsGroup>
        <SettingsRow
          title="Zwei-Faktor-Authentifizierung für alle Mitglieder verlangen"
          description="Verlangt einen Code bei der Anmeldung; Single Sign-on zählt als einer."
          control={<Switch aria-label="Zwei-Faktor-Authentifizierung verlangen" />}
        />
        <SettingsRow title="Identitätsanbieter" description="https://login.northwind.example/realms/northwind-labs/protocol/openid-connect" value="Verbunden" />
      </SettingsGroup>
    </div>
  );
}
export function Narrow() {
  return (
    <div className="w-360 max-w-full">
      <SettingsGroup>
        <SettingsRow
          title="Name"
          description="Shown to the members of your organizations."
          control={
            <div className="flex w-full items-center gap-8">
              <div className="min-w-0 flex-1">
                <Input aria-label="Name" size="sm" defaultValue="Ada Okafor" />
              </div>
              <Button size="sm">Save</Button>
            </div>
          }
        />
        <SettingsRow
          title="Currency"
          description="Spend, prices and budgets show in it."
          control={<Select size="sm" aria-label="Currency" options={currencies} defaultValue="USD" />}
        />
        <SettingsRow title="Email" description="owner@example.com" control={<Button size="sm">Change email</Button>} />
        <SettingsRow title="Show times in UTC" description="Request logs and the audit log use UTC." control={<Switch aria-label="Show times in UTC" />} />
        <SettingsRow title="Created" value="19 Jul 2026" />
      </SettingsGroup>
    </div>
  );
}

function OneRow({ force }: { force?: string }) {
  return (
    <div className="w-360">
      <SettingsGroup>
        <SettingsRow title="Sessions" description="Signed in on 3 devices" value="3 active" href="#" {...(force ? { "data-force": force } : {})} />
      </SettingsGroup>
    </div>
  );
}

export function ByTyping() {
  const [zone, setZone] = useState("Europe/Zurich");
  const [saving, setSaving] = useState(false);
  const answer = useRef(0);
  const save = (next: string | null) => {
    if (!next) return;
    setZone(next);
    setSaving(true);
    window.clearTimeout(answer.current);
    answer.current = window.setTimeout(() => setSaving(false), 1200);
  };
  return (
    <div className="w-full">
      <SettingsGroup>
        <SettingsRow
          title="Time zone of the reports"
          description="The days of a report begin and end in it."
          control={
            <div className="w-200">
              <Combobox size="sm" aria-label="Time zone of the reports" options={everyZone} value={zone} busy={saving} onValueChange={save} />
            </div>
          }
        />
      </SettingsGroup>
    </div>
  );
}
export function States() {
  return (
    <>
      <StateMatrix title="A row that leads on" columns={["Row"]}>
        {(["rest", "hover", "pressed", "focus"] as const).map((f) => (
          <StateRow key={f} label={f[0]!.toUpperCase() + f.slice(1)}>
            <StateCell id={`nav-${f}`}>
              <OneRow {...(f === "rest" ? {} : { force: f })} />
            </StateCell>
          </StateRow>
        ))}
      </StateMatrix>
      <StateSection title="Groups">
        <div className="flex w-560 flex-col gap-24">
          <Preferences />
          <Choices />
          <Typed />
          <Actions />
          <Facts />
          <Navigation />
          <Opened />
          <Wrong />
          <Narrow />
          <Long />
          <SettingsGroup>
            <SettingsRow title="Hover" description="A row under the pointer." value="Value" href="#" data-force="hover" />
            <SettingsRow title="Focus" value="Value" href="#" data-force="focus" />
            <SettingsRow title="Pressed" value="Value" href="#" data-force="pressed" />
            <SettingsRow
              title="Sent when"
              description="This install sends no email."
              control={<Select size="sm" aria-label="Sent when" options={times} defaultValue="now" disabled />}
            />
            <SettingsRow
              title="Model"
              control={
                <Select
                  appearance="ghost"
                  size="sm"
                  aria-label="Model"
                  options={[
                    { value: "a", label: "The project's own" },
                    { value: "b", label: "None" },
                  ]}
                  defaultValue="a"
                />
              }
            />
            <SettingsRow
              title="Organization id"
              description="Used by the Platform API."
              control={<CopyButton display="inline" value="org_01m5btmm86ee096rh834eenxs1" label="Copy organization id" />}
            />
            <SettingsRow title="Scheduled for deletion" description="Read-only until 3 Jan 2027; an owner can restore it." danger />
          </SettingsGroup>
          <SettingsPanel aria-label="Region" foot={<span>Moves tonight at 03:00</span>}>
            <Text>Requests are answered from Frankfurt. The move takes about a minute.</Text>
          </SettingsPanel>
          <SettingsPanel aria-label="Details" padding="compact">
            <Text variant="small" tone="secondary">
              Kaeso 3.1.0, Docker Compose
            </Text>
          </SettingsPanel>
          <SettingsGroup plain aria-label="Moves so far">
            <SettingsRow title="Frankfurt" value="Today, 03:00" href="#" />
            <SettingsRow title="Dublin" value="27 Dec" href="https://example.com" />
            <SettingsRow title="Hover" value="26 Dec" href="#" data-force="hover" />
          </SettingsGroup>
        </div>
      </StateSection>
    </>
  );
}
