import { Button, Dialog, SecretReveal, type CodeTab } from "@logicplanes/kaeso-ui";
import { SECRET } from "~/fixtures/kaeso";
import { StateSection } from "~/lib/states";

const URL = "https://kaeso.example.com";
const SIGNING = "whsec_BzG9HAkhhBtwuRA8p3pQw1PgIYkRP/CBBslrikkSheg=";
const TOKEN = "sk-kso-scim-Vb71QkzYt8LmCw3RxHd9PfGs2JnUa6Ze4TiKo5XqEyMr0Bvc";
const LINK = `${URL}/share/Vb71QkzYt8LmCw3RxHd9PfGs2JnUa6Ze4TiKo5Xq`;
const client: CodeTab[] = [
  {
    label: "~/.claude/settings.json",
    lang: "json",
    code: JSON.stringify({ env: { OTEL_EXPORTER_OTLP_ENDPOINT: `${URL}/ingest/otlp`, OTEL_EXPORTER_OTLP_HEADERS: `Authorization=Bearer ${SECRET}` } }, null, 2),
  },
];

export const meta = {
  title: "SecretReveal",
  description: "A key, token or link in the one moment it can be seen: read it, copy it, and paste the code that goes with it.",
  group: "Requests and routes",
  entry: "kaeso",
  import: "SecretReveal",
  variants: "MOMENTS",
  keyboard: [
    ["Enter", "Copies the secret"],
    ["Tab", "Selects the whole secret on the way through its field, for ⌘ C or Ctrl C"],
  ],
  a11y: [
    "When a dialog opens on it, the focus is on “Copy key”, whose description says that the secret is shown once.",
    "The secret is a read-only text box named after what it belongs to, such as “Key for checkout-web”.",
    "“Copy key” becomes “Copied” without changing size, and a screen reader hears it.",
    "The code shows the secret with its middle left out, and its copy button is called “Copy the full code”.",
    "Where the browser refuses to copy, the focus goes to the secret, selected, and the line under it says what to do.",
  ],
  instead: [
    { when: "A key that was made earlier, of which only the ends are known", use: "key-display" },
    { when: "A value one may copy again at any time", use: "copy-button" },
    { when: "Typing a secret in", use: "input" },
  ],
};
export const examples = [{ id: "created", title: "A new key", fn: "Created", minHeight: 420 }];
export const kinds = [
  { name: "A key", says: "with the code that uses it", fn: "Key", wide: true },
  { name: "With lines of your own", says: "for a client that has its key in a file", fn: "Client", wide: true },
  { name: "A signing secret", says: "for a service that checks what Kaeso sends", fn: "Signing" },
  { name: "A token", says: "for an identity provider", fn: "Token" },
  { name: "A link", says: "for whoever may open it", fn: "SharedLink" },
];
export const conditions = [
  { name: "Copied", fn: "Copied" },
  { name: "The browser refused to copy", fn: "Refused" },
];

export function Created() {
  return (
    <Dialog inline size="lg" title="Key created" description="Kaeso keeps only a hash of it, so nobody can look it up later." footer={<Button>Done</Button>}>
      <SecretReveal secret={SECRET} name="checkout-web" baseUrl={URL} model="gpt-5-mini" />
    </Dialog>
  );
}
export function Key() {
  return <SecretReveal secret={SECRET} name="checkout-web" baseUrl={URL} model="gpt-5-mini" />;
}
export function Client() {
  return <SecretReveal secret={SECRET} name="Claude Code" snippets={client} />;
}
export function Signing() {
  return <SecretReveal kind="secret" secret={SIGNING} name="On-call" />;
}
export function Token() {
  return <SecretReveal kind="token" secret={TOKEN} />;
}
export function SharedLink() {
  return <SecretReveal kind="link" secret={LINK} />;
}
export function Copied() {
  return <SecretReveal data-force="copied" secret={SECRET} />;
}
export function Refused() {
  return <SecretReveal data-force="failed" secret={SECRET} />;
}
export function States() {
  return (
    <>
      <StateSection title="With code">
        <div className="w-640 max-w-full">
          <Key />
        </div>
      </StateSection>
      <StateSection title="Copied">
        <div className="w-640 max-w-full">
          <Copied />
        </div>
      </StateSection>
      <StateSection title="The browser refused to copy">
        <div className="w-640 max-w-full">
          <Refused />
        </div>
      </StateSection>
      <StateSection title="In a narrow column">
        <div className="w-320 max-w-full">
          <Key />
        </div>
      </StateSection>
    </>
  );
}
