import { Button, ClientLogo, useHasClientLogo } from "@logicplanes/kaeso-ui";
import { StateCell, StateMatrix, StateRow } from "~/lib/states";

export const meta = {
  title: "ClientLogo",
  description: "The logo of an app that can use Kaeso, for the button that adds Kaeso to it.",
  group: "Small marks",
  entry: "kaeso",
  import: "ClientLogo, useHasClientLogo",
  a11y: ["The logo says nothing by itself: the button names the app, “Add to Claude”."],
  instead: [
    { when: "Which app sent a request", use: "provider-and-model" },
    { when: "Kaeso itself", use: "logo" },
  ],
};
export const examples = [
  {
    id: "buttons",
    title: "Add Kaeso to an app",
    fn: "AddTo",
    description: "Where there is no logo to show, `useHasClientLogo` says so, and the button has the app's name.",
  },
];

const CLIENTS = [
  { client: "chatgpt", name: "ChatGPT" },
  { client: "claude", name: "Claude" },
  { client: "cursor", name: "Grok Build" },
  { client: "github-copilot", name: "GitHub Copilot" },
] as const;

export function AddTo() {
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
export function States() {
  const hasLogo = useHasClientLogo();
  return (
    <StateMatrix title="Logos × states of their button" columns={["Rest", "Hover", "Focus", "Pressed"]}>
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
  );
}
