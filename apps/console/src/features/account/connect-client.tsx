import { useState } from "react";
import { Button, ClientLogo, CodeBlock, Dialog, Text, useHasClientLogo, type ClientMark } from "@logicplanes/kaeso-ui";
import { instanceOrigin } from "~/auth/addresses";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { common } from "~/i18n/common";

export const mcpUrl = (): string => `${instanceOrigin()}/mcp`;

const VSCODE_CONFIG = ".vscode/mcp.json";
const CLIENTS: readonly ClientMark[] = ["claude", "cursor", "github-copilot"];

const clientName = (client: ClientMark): string => (client === "claude" ? "Claude" : client === "cursor" ? "Grok Build" : "GitHub Copilot");

// Install links as Grok Build and VS Code document them: https://docs.grok.com/build/agents-window/mcp/install-links and
// https://code.visualstudio.com/docs/copilot/guides/mcp-developer-guide
const grokBuildLink = (): string => `cursor://anysphere.cursor-deeplink/mcp/install?name=kaeso&config=${btoa(JSON.stringify({ url: mcpUrl() }))}`;
const claudeLink = (): string =>
  `https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=Kaeso&connectorUrl=${encodeURIComponent(mcpUrl())}`;
const vscodeLink = (): string => `vscode:mcp/install?${encodeURIComponent(JSON.stringify({ name: "kaeso", type: "http", url: mcpUrl() }))}`;

function Steps({ client }: { client: ClientMark }) {
  const origin = instanceOrigin();
  if (client === "claude")
    return (
      <div className="flex flex-col gap-12">
        <Button variant="primary" fullWidth href={claudeLink()} target="_blank" rel="noopener noreferrer">
          {t("account.addToClaude", "Add to Claude")}
        </Button>
        <Text variant="small" tone="secondary">
          {t("account.connectClaudeApps", "For claude.ai, the desktop and mobile apps and Cowork: this adds Kaeso as a custom connector.")}
        </Text>
        <Text variant="small" tone="secondary">
          {t("account.connectClaudeServer", "In Claude Code, connect the server, then run /mcp to sign in.")}
        </Text>
        <CodeBlock copy lang="bash" code={`claude mcp add --transport http --scope user kaeso ${mcpUrl()}`} />
        <Text variant="small" tone="secondary">
          {t("account.connectClaudePlugin", "Optional: the plugin adds Kaeso's skill, which teaches your agent how to use the tools.")}
        </Text>
        <CodeBlock copy lang="text" code="/plugin install kaeso --marketplace logicplanes/kaeso" />
      </div>
    );
  if (client === "cursor")
    return (
      <div className="flex flex-col gap-12">
        <Button variant="primary" fullWidth href={grokBuildLink()} target="_self">
          {t("account.addToGrokBuild", "Add to Grok Build")}
        </Button>
        <Text variant="small" tone="secondary">
          {t("account.connectGrokBuildSignIn", "Grok Build (formerly Cursor) adds the server and asks you to sign in in its MCP settings.")}
        </Text>
        <Text variant="small" tone="secondary">
          {t("account.connectGrokBuildHint", "Or install Kaeso from the Grok Build Marketplace and enter {origin} as KAESO_URL.", { origin })}
        </Text>
      </div>
    );
  return (
    <div className="flex flex-col gap-12">
      <Button variant="primary" fullWidth href={vscodeLink()} target="_self">
        {t("account.addToVsCode", "Add to VS Code")}
      </Button>
      <CodeBlock copy title={VSCODE_CONFIG} lang="json" code={JSON.stringify({ servers: { kaeso: { type: "http", url: mcpUrl() } } }, null, 2)} />
    </div>
  );
}

export function ConnectClients() {
  // Two names beside one logo look as if a name had failed to load, so the row shows logos only when every client has one.
  const showsLogos = CLIENTS.every(useHasClientLogo());
  const [client, setClient] = useState<ClientMark | null>(null);
  const [shown, setShown] = useState<ClientMark>("claude");
  return (
    <>
      <span className={showsLogos ? "flex gap-8" : "flex min-w-0 flex-wrap gap-6"}>
        {CLIENTS.map((c) => {
          const add = {
            "aria-label": t("account.connectClient", "Add to {client}", { client: clientName(c) }),
            onClick: () => {
              setShown(c);
              setClient(c);
            },
          } as const;
          return showsLogos ? (
            <Button key={c} {...add} size="sm" icon={<ClientLogo client={c} />} />
          ) : (
            <Button key={c} {...add} size="xs">
              {clientName(c)}
            </Button>
          );
        })}
      </span>
      <Dialog
        open={client !== null}
        onOpenChange={(open) => !open && setClient(null)}
        size={shown === "claude" ? "md" : "sm"}
        title={t("account.connectTitle", "Add Kaeso to {client}", { client: clientName(shown) })}
        description={t("account.connectLead", "Your agent signs in through your browser, and you choose what it may do.")}
        footer={
          <>
            <Button variant="ghost" className="mr-auto" href={docsPage("/api/mcp")}>
              {t("account.connectDocs", "Documentation")}
            </Button>
            <Dialog.Close>
              <Button>{common.close()}</Button>
            </Dialog.Close>
          </>
        }
      >
        <Steps client={shown} />
      </Dialog>
    </>
  );
}
