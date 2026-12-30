import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertDialog,
  Button,
  ClientLogo,
  CodeBlock,
  CopyButton,
  Dialog,
  DialogScope,
  Empty,
  List,
  Section,
  SettingsGroup,
  SettingsRow,
  Text,
  icons,
  useHasClientLogo,
  type ClientMark,
} from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { api } from "~/api/client";
import type { PortalGrantView } from "~/api/generated/types";
import { projectToolViews } from "~/api/queries/invalidation";
import { portalGrantsQuery } from "~/api/queries/tools";
import { useApiMutation } from "~/auth/mutation";
import { useProjectRights } from "~/auth/rights";
import { usePartyName } from "~/features/project/keys/party";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";
import { LastUsed } from "~/kaeso/last-used";
import { hostOf, portalUrl } from "~/kaeso/mcp-servers";
import { ServerMark } from "~/kaeso/tool-facts";
import { withUnseen } from "~/kaeso/unseen";
import { toast } from "~/shell/toast";
import { tRich } from "~/i18n/rich";
import { Named } from "~/kaeso/named";

const VSCODE_CONFIG = ".vscode/mcp.json";
const CLIENTS: readonly ClientMark[] = ["claude", "chatgpt", "cursor", "github-copilot"];

const clientName = (client: ClientMark): string =>
  client === "claude" ? "Claude" : client === "chatgpt" ? "ChatGPT" : client === "cursor" ? "Grok Build" : "GitHub Copilot";

// Install links as Grok Build and VS Code document them: https://docs.grok.com/build/agents-window/mcp/install-links and
// https://code.visualstudio.com/docs/copilot/guides/mcp-developer-guide
const grokBuildLink = (url: string): string => `cursor://anysphere.cursor-deeplink/mcp/install?name=kaeso&config=${btoa(JSON.stringify({ url }))}`;
const vscodeLink = (url: string): string => `vscode:mcp/install?${encodeURIComponent(JSON.stringify({ name: "kaeso", type: "http", url }))}`;

function Steps({ client, url }: { client: ClientMark; url: string }) {
  if (client === "claude")
    return (
      <div className="flex flex-col gap-12">
        <Text>{t("project.tools.claudeSteps", "In Claude, open Settings › Connectors, choose Add custom connector and paste the portal address.")}</Text>
        <CodeBlock copy title={t("project.tools.claudeCode", "Claude Code")} lang="bash" code={`claude mcp add --transport http kaeso ${url}`} />
      </div>
    );
  if (client === "chatgpt")
    return <Text>{t("project.tools.chatgptSteps", "In ChatGPT, open Settings › Apps & Connectors, create a connector and paste the portal address.")}</Text>;
  if (client === "cursor")
    return (
      <div className="flex flex-col gap-12">
        <Button variant="primary" fullWidth href={grokBuildLink(url)} target="_self">
          {t("account.addToGrokBuild", "Add to Grok Build")}
        </Button>
        <Text variant="small" tone="secondary">
          {t("account.connectGrokBuildSignIn", "Grok Build (formerly Cursor) adds the server and asks you to sign in in its MCP settings.")}
        </Text>
      </div>
    );
  return (
    <div className="flex flex-col gap-12">
      <Button variant="primary" fullWidth href={vscodeLink(url)} target="_self">
        {t("account.addToVsCode", "Add to VS Code")}
      </Button>
      <CodeBlock copy title={VSCODE_CONFIG} lang="json" code={JSON.stringify({ servers: { kaeso: { type: "http", url } } }, null, 2)} />
    </div>
  );
}

export function ConnectTab({ org, project }: { org: string; project: string }) {
  const url = portalUrl(project);
  const [client, setClient] = useState<ClientMark | null>(null);
  const [shown, setShown] = useState<ClientMark>("claude");
  // One client with a logo beside one without looks as if a picture had failed to load.
  const showsLogos = CLIENTS.every(useHasClientLogo());
  return (
    // The column of the project's Settings, which has the gutter within it.
    <div className="mx-auto mt-8 w-full max-w-settings">
      <div className="@container mx-gutter mb-24">
        <Section
          spacing="settings"
          title={t("project.tools.address", "Portal address")}
          description={t("project.tools.addressHint", "Clients add this address and sign in with a Kaeso account.")}
        >
          <SettingsGroup>
            <SettingsRow
              title={
                <Text mono className="wrap-anywhere">
                  {url}
                </Text>
              }
              control={<CopyButton value={url} label={t("project.tools.copyAddress", "Copy portal address")} />}
            />
          </SettingsGroup>
        </Section>
        <Section
          spacing="settings"
          title={t("project.tools.addToClient", "Add to a client")}
          description={t("project.tools.addToClientHint", "Each person signs in and allows the client in their browser.")}
        >
          <SettingsGroup>
            {CLIENTS.map((c) => (
              <SettingsRow
                key={c}
                title={
                  showsLogos ? (
                    <span className="flex items-center gap-12">
                      <ClientLogo client={c} />
                      {clientName(c)}
                    </span>
                  ) : (
                    clientName(c)
                  )
                }
                control={
                  <Button
                    size="sm"
                    aria-label={t("account.connectClient", "Add to {client}", { client: clientName(c) })}
                    onClick={() => {
                      setShown(c);
                      setClient(c);
                    }}
                  >
                    {t("project.tools.addClient", "Add")}
                  </Button>
                }
              />
            ))}
            <SettingsRow
              title={t("project.tools.ownAgent", "Your own agent")}
              description={t("project.tools.ownAgentHint", "Calls the portal with an API key that may use tools.")}
              control={
                <Button size="sm" href={`/orgs/${org}/projects/${project}/keys?create=true`}>
                  {t("project.tools.createKey", "Create an API key")}
                </Button>
              }
            />
          </SettingsGroup>
        </Section>
        <ConnectedClients org={org} project={project} />
        <Dialog
          open={client !== null}
          onOpenChange={(open) => !open && setClient(null)}
          size={shown === "claude" ? "md" : "sm"}
          title={t("project.tools.connectTitle", "Add this portal to {client}", { client: clientName(shown) })}
          description={t("project.tools.connectLead", "The client asks you to sign in to Kaeso and to allow it.")}
        >
          <Steps client={shown} url={url} />
        </Dialog>
      </div>
    </div>
  );
}

/** A client registers itself, so its name is a stranger's text like any other. */
const nameOf = (grant: PortalGrantView): string => withUnseen(grant.client_name);

function ConnectedClients({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const partyName = usePartyName(org, project);
  const canManage = rights.has("tools.manage");
  const grants = useQuery(portalGrantsQuery(org, project));
  const [leaving, setLeaving] = useState<PortalGrantView | null>(null);
  const [open, setOpen] = useState(false);
  const list = grants.data ?? [];
  return (
    <Section title={t("project.tools.connected", "Connected clients")} spacing="settings">
      <List
        inset
        density="comfortable"
        // The address it receives sign-ins at is what tells a client from one that only takes its name.
        wrapSubtitle
        aria-label={t("project.tools.connected", "Connected clients")}
        loading={grants.isPending}
        empty={
          grants.isError ? (
            <LoadFailed query={grants} title={t("project.tools.clientsFailed", "The connected clients couldn't load")} />
          ) : (
            <Empty
              size="card"
              icon={icons.agent}
              title={t("project.tools.noClients", "No clients connected yet")}
              description={t("project.tools.noClientsHint", "Clients appear here once someone signs in to the portal from them.")}
            />
          )
        }
        items={list.map((g) => ({
          id: g.id,
          textValue: nameOf(g),
          leading: <ServerMark name={nameOf(g)} size={32} />,
          title: nameOf(g),
          subtitle: t("project.tools.clientFor", "{person} · receives sign-ins at {host}", {
            person: partyName({ kind: "user", id: g.user }),
            host: hostOf(g.redirect_uri),
          }),
          meta: (
            <Text variant="small" tone="secondary">
              {t("project.tools.connectedAt", "Connected {when}", { when: formatRelative(g.created_at) })}
            </Text>
          ),
          date: <LastUsed at={g.last_used_at} />,
          actions: canManage ? (
            <Button
              size="xs"
              onClick={() => {
                setLeaving(g);
                setOpen(true);
              }}
            >
              {t("project.tools.disconnect", "Disconnect")}
            </Button>
          ) : null,
        }))}
      />
      {leaving && (
        <DialogScope open={open}>
          <Disconnect org={org} project={project} grant={leaving} open={open} onOpenChange={setOpen} />
        </DialogScope>
      )}
    </Section>
  );
}

function Disconnect({
  org,
  project,
  grant,
  open,
  onOpenChange,
}: {
  org: string;
  project: string;
  grant: PortalGrantView;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const remove = useApiMutation({
    mutationFn: async () => {
      await api.DELETE("/platform/v1/orgs/{org}/projects/{project}/portal-grants/{grant}", { params: { path: { org, project, grant: grant.id } } });
    },
    invalidates: [projectToolViews(org)],
    onSuccess: () => {
      onOpenChange(false);
      toast(t("project.tools.disconnected", "{client} disconnected", { client: nameOf(grant) }));
    },
    onError: () => onOpenChange(false),
  });
  return (
    <AlertDialog
      open={open}
      onOpenChange={onOpenChange}
      tone="warning"
      title={t("project.tools.disconnectTitle", "Disconnect client?")}
      description={tRich("project.tools.disconnectHint", "{client} is signed out at once and has to sign in again to call tools.", {
        client: <Named>{nameOf(grant)}</Named>,
      })}
      confirmLabel={t("project.tools.disconnect", "Disconnect")}
      loading={remove.isPending}
      onConfirm={() => remove.mutateAsync()}
    />
  );
}
