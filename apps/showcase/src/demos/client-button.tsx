import { Button, ClientButton, icons } from "@logicplanes/kaeso-ui";
import { Matrix, STATE_COLUMNS, StateSection } from "~/lib/states";

export const meta = {
  title: "ClientButton",
  description:
    "An agent client, such as ChatGPT, Claude, Grok Build (formerly Cursor) or GitHub Copilot, as a button that opens how to connect it: its mark in a raised circle, or its name in a pill where Kaeso may not show the mark.",
  group: "Kaeso",
  entry: "kaeso",
  import: "ClientButton",
  a11y: [
    "A button named by `aria-label`, which is also its tooltip; the mark is decorative, and the name in a pill is part of the label.",
    "32px tall, with a 44px hit area on touch screens.",
  ],
};
export const examples = [{ id: "clients", title: "Clients", fn: "Clients" }];

export function Clients() {
  return (
    <div className="flex flex-wrap justify-center gap-8">
      <ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" />
      <ClientButton client="claude" aria-label="Add to Claude" name="Claude" />
      <ClientButton client="cursor" aria-label="Add to Grok Build" name="Grok Build" />
      <ClientButton client="github-copilot" aria-label="Add to GitHub Copilot" name="GitHub Copilot" />
    </div>
  );
}

const CLIENTS = [
  ["chatgpt", "Add to ChatGPT", "ChatGPT"],
  ["claude", "Add to Claude", "Claude"],
  ["cursor", "Add to Grok Build", "Grok Build"],
  ["github-copilot", "Add to GitHub Copilot", "GitHub Copilot"],
] as const;

export function States() {
  return (
    <>
      <Matrix
        title="Clients × states"
        rows={CLIENTS.map(([client, label, name]) => ({ label: client, client, action: label, name }))}
        columns={STATE_COLUMNS.filter((c) => c.label !== "Disabled")}
        render={(r, p) => <ClientButton client={r.client} aria-label={r.action} name={r.name} {...p} />}
      />
      <StateSection title="Beside other header buttons">
        <div className="flex flex-wrap items-center gap-8">
          <Button size="sm" variant="secondary" icon={icons.help} aria-label="Help" />
          <ClientButton client="chatgpt" aria-label="Add to ChatGPT" name="ChatGPT" />
          <ClientButton client="claude" aria-label="Add to Claude" name="Claude" />
          <Button size="sm">Connect</Button>
        </div>
      </StateSection>
    </>
  );
}
