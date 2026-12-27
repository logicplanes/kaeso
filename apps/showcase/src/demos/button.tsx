import { useState } from "react";
import {
  Button,
  ClientLogo,
  CopyButton,
  Input,
  Section,
  Select,
  SettingsGroup,
  SettingsRow,
  Toolbar,
  icons,
  useHasClientLogo,
  KAESO_BUTTON_VARIANTS,
  type ButtonVariant,
  type ButtonSize,
} from "@logicplanes/kaeso-ui";
import { StateMatrix, StateRow, StateCell, StateSection } from "~/lib/states";

export const meta = {
  title: "Button",
  description: "Does something when it is pressed: creates a key, saves a form, opens a question. One on a page stands out, the others stay quiet.",
  group: "Buttons and links",
  entry: "button",
  import: "Button, ClientLogo",
  keyboard: [
    ["Enter", "Activates the button"],
    ["Space", "Activates the button"],
    ["Tab", "Moves focus to the next control; a disabled button with a reason stays focusable"],
  ],
  a11y: [
    'Renders a native <button type="button">, or an <a> when href is set.',
    "A button with an icon and no label is a circle. Its aria-label is required by the types and also shows as its tooltip, with a shortcut as key caps, so sighted and screen-reader users get the same name.",
    "Loading sets aria-busy at once and keeps the button focusable; clicks are ignored until it finishes. The spinner shows once the work has taken 300ms, for at least 400ms. The width never changes.",
    "With disabledReason, the button uses aria-disabled instead of disabled so keyboard users can reach the tooltip that explains why.",
    "Primary and danger labels measure at least 4.5:1 on their fills in both themes.",
    "With pressed, it is a toggle button (aria-pressed), named by its label; the selector's box is decoration.",
  ],
  instead: [
    { when: "Going to another page from a sentence or a list", use: "link" },
    { when: "One of a few choices that are all worth seeing", use: "segmented" },
    { when: "A setting that is on or off", use: "switch" },
    { when: "Several actions for one thing", use: "menu" },
    { when: "Copying a value", use: "copy-button" },
  ],
};

export const examples = [
  { id: "form", title: "In a form", fn: "InAForm" },
  {
    id: "line-end",
    title: "At the end of a line",
    fn: "LineEnd",
    description: "A quiet button's word or icon ends on the edge everything else ends on.",
  },
  { id: "bar", title: "In a bar", fn: "InABar", description: "Beside selects, a filter that is on or off has their shape and a box to tick." },
  { id: "full-width", title: "Full width", fn: "FullWidth", description: "On a page of its own, such as sign-in. While it works, the word stays." },
  {
    id: "client-logo",
    title: "With a client's logo",
    fn: "WithClientLogo",
    description:
      "A circle with the client's own logo in the icon's place; the tooltip and the accessible name say what it does. A client without a logo keeps its name.",
  },
  { id: "count-shortcut", title: "Count and shortcut", fn: "CountShortcut" },
  { id: "link", title: "As a link", fn: "AsLink", description: "With href the button renders a link through LinkProvider." },
];

export const kinds = [
  { name: "Primary", says: "for the one thing a page is there for", fn: "Primary" },
  { name: "Secondary", says: "for everything else that needs an outline to be found", fn: "Secondary" },
  { name: "Ghost", says: "in bars and rows, and to step back", fn: "Ghost" },
  { name: "Quiet", says: "where even a ghost is too loud, under an answer or in a field", fn: "Quiet" },
  { name: "Danger, outlined", says: "opens the question before something is lost", fn: "DangerOutlined" },
  { name: "Danger", says: "answers that question", fn: "Danger" },
  { name: "Selector", says: "for a filter that is on or off", fn: "Selector" },
  { name: "Link", says: "for an action inside a sentence", fn: "LinkVariant" },
  { name: "Icon alone", says: "where the picture is known; its name is a tooltip", fn: "IconOnly" },
  { name: "Four heights", says: "inside a row, on a page, in a form, on a page of its own", fn: "Sizes", wide: true },
];

export const conditions = [
  { name: "Busy", fn: "Busy" },
  { name: "Busy, with an icon", fn: "BusyWithIcon" },
  { name: "Off", fn: "Off" },
  { name: "Off, and it says why", fn: "OffWithReason" },
  { name: "On", fn: "On" },
  { name: "Too long for its place", fn: "TooLong" },
];

export function InAForm() {
  const [name, setName] = useState("Checkout worker");
  const [saving, setSaving] = useState(false);
  const create = () => {
    setSaving(true);
    setTimeout(() => setSaving(false), 1600);
  };
  return (
    <div className="flex w-360 max-w-full flex-col gap-20">
      <Input label="Name" value={name} onChange={(e) => setName(e.target.value)} />
      <div className="flex justify-end gap-8">
        <Button onClick={() => setName("")}>Cancel</Button>
        <Button variant="primary" loading={saving} disabled={!name} onClick={create}>
          Create key
        </Button>
      </div>
    </div>
  );
}

export function LineEnd() {
  return (
    <div className="w-560 max-w-full">
      <Section
        spacing="settings"
        title="Sessions"
        actions={
          <Button variant="ghost" size="sm">
            End all others
          </Button>
        }
      >
        <SettingsGroup>
          <SettingsRow
            title="Chrome on macOS"
            description="Signed in 2 hours ago"
            control={
              <Button variant="ghost" size="sm">
                End session
              </Button>
            }
          />
          <SettingsRow
            title="Sign in with Kaeso CLI"
            description="kaeso login https://kaeso.example.com"
            control={<CopyButton value="kaeso login https://kaeso.example.com" aria-label="Copy the command" size="sm" />}
          />
          <SettingsRow title="Passkey" description="Added in July" control={<Button variant="ghost" size="sm" icon={icons.more} aria-label="More actions" />} />
        </SettingsGroup>
      </Section>
    </div>
  );
}

export function InABar() {
  const [agents, setAgents] = useState(true);
  return (
    <div className="w-full">
      <Toolbar aria-label="Audit log">
        <Select size="sm" aria-label="Actor" placeholder="Any actor" options={[{ value: "ada", label: "Ada Okafor" }]} value={null} onValueChange={() => {}} />
        <Button variant="selector" size="sm" pressed={agents} onPressedChange={setAgents}>
          Agents
        </Button>
        <Toolbar.Spacer />
        <Button size="sm" leadingIcon={icons.download}>
          Export CSV
        </Button>
        <Button variant="ghost" size="sm" icon={icons.more} aria-label="More actions" />
      </Toolbar>
    </div>
  );
}

export function Primary() {
  return (
    <Button variant="primary" leadingIcon={icons.add}>
      Create key
    </Button>
  );
}

export function Secondary() {
  return <Button leadingIcon={icons.download}>Export CSV</Button>;
}

export function Ghost() {
  return <Button variant="ghost">Cancel</Button>;
}

export function Quiet() {
  return (
    <Button variant="quiet" leadingIcon={icons.copy}>
      Copy details
    </Button>
  );
}

export function DangerOutlined() {
  return <Button variant="danger-secondary">Archive project</Button>;
}

export function Danger() {
  return <Button variant="danger">Delete key</Button>;
}

export function Selector() {
  const [on, setOn] = useState(true);
  return (
    <Button variant="selector" size="sm" pressed={on} onPressedChange={setOn}>
      Only overridden
    </Button>
  );
}

export function LinkVariant() {
  return (
    <p className="text-body text-fg-secondary">
      No keys yet.{" "}
      <Button variant="link" size="sm">
        Create the first key
      </Button>
    </p>
  );
}

export function Sizes() {
  return (
    <div className="flex flex-wrap items-center justify-center gap-12">
      <Button size="xs">Show 3 more</Button>
      <Button size="sm">Export CSV</Button>
      <Button size="md">Save changes</Button>
      <Button size="xl">Continue with email</Button>
    </div>
  );
}

export function IconOnly() {
  return (
    <div className="flex items-center gap-8">
      <Button size="sm" icon={icons.filter} aria-label="Filter" />
      <Button size="sm" variant="ghost" icon={icons.search} aria-label="Search" shortcut={["mod", "k"]} />
      <Button size="sm" variant="primary" icon={icons.add} aria-label="Create key" />
    </div>
  );
}

export function Busy() {
  return (
    <Button variant="primary" loading>
      Save changes
    </Button>
  );
}

export function BusyWithIcon() {
  return (
    <Button loading leadingIcon={icons.refresh}>
      Check now
    </Button>
  );
}

export function Off() {
  return <Button disabled>Save changes</Button>;
}

export function OffWithReason() {
  return (
    <Button variant="primary" disabled disabledReason="Add a provider key first">
      Add model
    </Button>
  );
}

export function On() {
  const [on, setOn] = useState(true);
  return (
    <Button variant="ghost" size="sm" leadingIcon={icons.list} pressed={on} onPressedChange={setOn}>
      Questions
    </Button>
  );
}

export function TooLong() {
  return (
    <div className="w-160">
      <Button fullWidth>Read the gateway setup guide</Button>
    </div>
  );
}

const CLIENTS = [
  { client: "chatgpt", name: "ChatGPT" },
  { client: "claude", name: "Claude" },
  { client: "cursor", name: "Grok Build" },
  { client: "github-copilot", name: "GitHub Copilot" },
] as const;

export function WithClientLogo() {
  const hasLogo = useHasClientLogo();
  return (
    <div className="flex flex-wrap items-center gap-8">
      {CLIENTS.map(({ client, name }) =>
        hasLogo(client) ? (
          <Button key={client} size="sm" icon={<ClientLogo client={client} />} aria-label={`Add to ${name}`} />
        ) : (
          <Button key={client} size="sm" aria-label={`Add to ${name}`}>
            {name}
          </Button>
        ),
      )}
    </div>
  );
}

export function CountShortcut() {
  return (
    <div className="flex flex-wrap items-center gap-12">
      <Button count={12}>Requests</Button>
      <Button variant="primary" shortcut={["mod", "enter"]}>
        Create key
      </Button>
    </div>
  );
}

export function AsLink() {
  return (
    <Button href="https://docs.kaeso.app" trailingIcon={icons.externalLink}>
      Read the gateway setup guide
    </Button>
  );
}

export function FullWidth() {
  const [busy, setBusy] = useState(false);
  return (
    <div className="w-320 max-w-full">
      <Button
        variant="primary"
        size="xl"
        fullWidth
        loading={busy}
        onClick={() => {
          setBusy(true);
          setTimeout(() => setBusy(false), 1600);
        }}
      >
        Sign in
      </Button>
    </div>
  );
}

export function DoOnePrimary() {
  return (
    <div className="flex flex-wrap items-center gap-8">
      <Button variant="ghost">Cancel</Button>
      <Button variant="primary">Create key</Button>
    </div>
  );
}

export function DontTwoPrimaries() {
  return (
    <div className="flex flex-wrap items-center gap-8">
      <Button variant="primary">Cancel</Button>
      <Button variant="primary">Create key</Button>
    </div>
  );
}

const VARIANTS = Object.keys(KAESO_BUTTON_VARIANTS.variant) as ButtonVariant[];
const SIZES = Object.keys(KAESO_BUTTON_VARIANTS.size) as ButtonSize[];
const STATE_SETS: [string, Record<string, unknown>][][] = [
  [
    ["Rest", {}],
    ["Hover", { "data-force": "hover" }],
    ["Focus", { "data-force": "focus" }],
    ["Pressed", { "data-force": "pressed" }],
  ],
  [
    ["Open", { "data-force": "open" }],
    ["Disabled", { disabled: true }],
    ["Soft-disabled", { disabled: true, disabledReason: "Ask an owner to create keys" }],
    ["Loading", { loading: true }],
  ],
];

export function States() {
  const hasLogo = useHasClientLogo();
  return (
    <>
      {STATE_SETS.map((states, i) => (
        <StateMatrix key={`icon-${i}`} title={i === 0 ? "Icon only × states" : "Icon only × more states"} columns={states.map(([s]) => s)}>
          {VARIANTS.filter((v) => v !== "link").map((v) => (
            <StateRow key={v} label={v}>
              {states.map(([s, p]) => (
                <StateCell key={s} id={`icon-${v}-${s.toLowerCase()}`}>
                  <Button variant={v} size="sm" icon={icons.filter} aria-label="Filter" tooltip={false} {...p} />
                </StateCell>
              ))}
            </StateRow>
          ))}
        </StateMatrix>
      ))}
      {STATE_SETS.map((states, i) => (
        <StateMatrix key={i} title={i === 0 ? "Variants × states" : "Variants × more states"} columns={states.map(([s]) => s)}>
          {VARIANTS.map((v) => (
            <StateRow key={v} label={v}>
              {states.map(([s, p]) => (
                <StateCell key={s} id={`${v}-${s.toLowerCase()}`}>
                  <Button variant={v} {...p}>
                    Add key
                  </Button>
                </StateCell>
              ))}
            </StateRow>
          ))}
        </StateMatrix>
      ))}
      <StateMatrix title="Variants × content" columns={["Shortcut", "Count", "As a link"]}>
        {VARIANTS.filter((v) => v !== "link").map((v) => (
          <StateRow key={v} label={v}>
            <StateCell>
              <Button variant={v} shortcut={["mod", "enter"]}>
                Send
              </Button>
            </StateCell>
            <StateCell>
              <Button variant={v} count={3}>
                Logs
              </Button>
            </StateCell>
            <StateCell>
              <Button variant={v} href="/docs/keys">
                Open docs
              </Button>
            </StateCell>
          </StateRow>
        ))}
      </StateMatrix>
      {[
        ["Label", "Leading icon", "Trailing icon"],
        ["Circle", "Count", "Loading"],
      ].map((cols, i) => (
        <StateMatrix key={cols[0]} title={i === 0 ? "Sizes × content" : "Sizes × more content"} columns={cols}>
          {SIZES.map((s) => (
            <StateRow key={s} label={s}>
              {i === 0 ? (
                <>
                  <StateCell>
                    <Button size={s}>Save</Button>
                  </StateCell>
                  <StateCell>
                    <Button size={s} leadingIcon={icons.add}>
                      Add
                    </Button>
                  </StateCell>
                  <StateCell>
                    <Button size={s} trailingIcon={icons.chevronDown}>
                      Period
                    </Button>
                  </StateCell>
                </>
              ) : (
                <>
                  <StateCell>
                    <Button size={s} icon={icons.filter} aria-label="Filter" />
                  </StateCell>
                  <StateCell>
                    <Button size={s} count={8}>
                      Logs
                    </Button>
                  </StateCell>
                  <StateCell>
                    <Button size={s} variant="primary" loading leadingIcon={icons.add}>
                      Add
                    </Button>
                  </StateCell>
                </>
              )}
            </StateRow>
          ))}
        </StateMatrix>
      ))}
      <StateMatrix title="On or off × states" columns={["Rest", "Hover", "Focus", "Pressed", "Disabled"]}>
        {(["selector", "ghost", "quiet"] as const).flatMap((v) =>
          [false, true].map((on) => (
            <StateRow key={`${v}-${on}`} label={`${v}, ${on ? "on" : "off"}`}>
              {["", "hover", "focus", "pressed", "disabled"].map((force) => (
                <StateCell key={force} id={`toggle-${v}-${on ? "on" : "off"}-${force || "rest"}`}>
                  <Button
                    variant={v}
                    size="sm"
                    pressed={on}
                    disabled={force === "disabled"}
                    {...(force && force !== "disabled" ? { "data-force": force } : {})}
                  >
                    Agents
                  </Button>
                </StateCell>
              ))}
            </StateRow>
          )),
        )}
      </StateMatrix>
      <StateSection title="Full width, at rest and busy">
        <div className="flex w-320 flex-col gap-12">
          <Button variant="primary" size="xl" fullWidth>
            Sign in
          </Button>
          <Button variant="primary" size="xl" fullWidth loading>
            Sign in
          </Button>
          <Button fullWidth loading>
            Continue with email
          </Button>
        </div>
      </StateSection>
      <StateSection title="Quiet buttons on every ground">
        <div className="flex flex-wrap gap-12">
          {["bg-panel shadow-ring", "bg-raised shadow-xs", "bg-fill-1", "bg-fill-2"].map((ground) => (
            <div key={ground} className={`flex gap-4 rounded-group p-12 ${ground}`}>
              {["", "hover", "pressed"].map((force) => (
                <Button
                  key={force}
                  variant="ghost"
                  size="sm"
                  icon={icons.more}
                  aria-label="More actions"
                  tooltip={false}
                  {...(force ? { "data-force": force } : {})}
                />
              ))}
            </div>
          ))}
        </div>
      </StateSection>
      <StateMatrix title="Clients' logos × states" columns={["Rest", "Hover", "Focus", "Pressed"]}>
        {CLIENTS.filter(({ client }) => hasLogo(client)).map(({ client, name }) => (
          <StateRow key={client} label={client}>
            {["", "hover", "focus", "pressed"].map((force) => (
              <StateCell key={force} id={`client-${client}-${force || "rest"}`}>
                <Button
                  size="sm"
                  icon={<ClientLogo client={client} />}
                  aria-label={`Add to ${name}`}
                  tooltip={false}
                  {...(force ? { "data-force": force } : {})}
                />
              </StateCell>
            ))}
          </StateRow>
        ))}
      </StateMatrix>
      <StateSection title="A client's logo beside other header buttons">
        <div className="flex flex-wrap items-center gap-8">
          <Button size="sm" icon={icons.help} aria-label="Help" />
          <Button size="sm" icon={<ClientLogo client="github-copilot" />} aria-label="Add to GitHub Copilot" />
          <Button size="sm">Connect</Button>
        </div>
      </StateSection>
      <StateSection title="Inside a sentence">
        <div className="flex max-w-320 flex-col gap-12">
          <p className="text-body text-fg-secondary">
            No keys yet.{" "}
            <Button variant="link" size="sm">
              Create the first key
            </Button>{" "}
            to send a request.
          </p>
          <p className="text-body text-fg-secondary">
            No keys yet.{" "}
            <Button variant="link" size="sm" data-force="focus">
              Create the first key
            </Button>{" "}
            to send a request.
          </p>
        </div>
      </StateSection>
      <StateSection title="Long labels and narrow containers">
        <div className="flex w-320 flex-col gap-12">
          <Button fullWidth variant="primary">
            Create key for production
          </Button>
          <div className="w-160">
            <Button>Read the gateway setup guide</Button>
          </div>
          <div className="w-160">
            <Button variant="danger-secondary">Projektschlüssel endgültig löschen</Button>
          </div>
          <div className="w-160">
            <Button leadingIcon={icons.add} variant="primary">
              Dienstkonto hinzufügen
            </Button>
          </div>
        </div>
      </StateSection>
    </>
  );
}
