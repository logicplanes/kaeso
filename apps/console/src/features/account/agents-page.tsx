import { useQuery } from "@tanstack/react-query";
import { Badge, Empty, Link, Section, SettingsGroup, SettingsRow, icons } from "@logicplanes/kaeso-ui";
import { agentDates, agentLabel } from "~/format/agent";
import { docsPage } from "~/format/docs";
import { agentCatalogueQuery, agentsQuery, grantableQuery } from "~/api/queries/agents";
import { instanceOrigin } from "~/auth/addresses";
import { ConnectClients, mcpUrl } from "~/features/account/connect-client";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";
import { tRich } from "~/i18n/rich";
import { CopyRow } from "~/kaeso/setting-controls";
import { fromGrant, summary } from "~/kaeso/agent-grant";
import { RowsLoading, SettingsPage } from "~/shell/settings-page";

export function AgentsPage() {
  const login = `kaeso login ${instanceOrigin()}`;
  const agents = useQuery(agentsQuery);
  const cat = useQuery(agentCatalogueQuery);
  const grantable = useQuery(grantableQuery);
  const list = agents.data ?? [];
  return (
    <SettingsPage title={t("account.agents", "Agents")} context={t("account.title", "Account")}>
      <Section spacing="settings" title={t("account.connectAgent", "Connect an agent")}>
        <SettingsGroup>
          <CopyRow title={t("account.mcpServer", "MCP server")} value={mcpUrl()} label={t("account.copyMcpUrl", "Copy the MCP server address")}>
            <ConnectClients />
          </CopyRow>
          <CopyRow
            title={t("account.cli", "Sign in with Kaeso CLI")}
            note={tRich("account.cliNotInstalled", "Not installed yet? {link}", {
              link: (
                <Link href={docsPage("/cli/install")} external>
                  {t("keys.installCli", "Install the kaeso command")}
                </Link>
              ),
            })}
            value={login}
            label={t("account.copyCliLogin", "Copy the CLI sign-in command")}
          />
        </SettingsGroup>
      </Section>
      <Section spacing="settings" title={t("account.connectedAgents", "Connected agents")}>
        {agents.isError ? (
          <LoadFailed size="compact" query={agents} title={t("account.agentsFailed", "Your agents couldn't load")} />
        ) : agents.isPending ? (
          <RowsLoading rows={2} />
        ) : list.length === 0 ? (
          <Empty
            size="card"
            icon={icons.agent}
            title={t("account.noAgents", "No agents yet")}
            description={t("account.noAgentsHint", "Agents are Kaeso CLI and MCP clients that act for you, with the rights you give them.")}
          />
        ) : (
          <SettingsGroup>
            {list.map((a) => {
              const label = agentLabel(a);
              return (
                <SettingsRow
                  key={a.id}
                  href={`/settings/account/agents/${a.id}`}
                  title={
                    <span className="flex flex-wrap items-center gap-8">
                      {a.name}
                      {label && <Badge>{label}</Badge>}
                    </span>
                  }
                  description={
                    <span className="flex flex-col gap-2">
                      {cat.data && grantable.data && <span>{summary(cat.data, grantable.data, fromGrant(a.grant, grantable.data))}</span>}
                      <span>{agentDates(a)}</span>
                    </span>
                  }
                />
              );
            })}
          </SettingsGroup>
        )}
      </Section>
    </SettingsPage>
  );
}
