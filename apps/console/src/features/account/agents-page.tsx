import { useQuery } from "@tanstack/react-query";
import { Badge, Code, CopyButton, Empty, Section, SettingsGroup, SettingsRow, icons } from "@logicplanes/kaeso-ui";
import { agentDates, agentLabel } from "~/format/agent";
import { agentCatalogueQuery, agentsQuery, grantableQuery } from "~/api/queries/agents";
import { instanceOrigin } from "~/auth/addresses";
import { ConnectClients, mcpUrl } from "~/features/account/connect-client";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";
import { fromGrant, summary } from "~/kaeso/agent-grant";
import { SettingsLoading, SettingsPage } from "~/shell/settings-page";

function CopySnippet({ value, label }: { value: string; label: string }) {
  return (
    <span className="flex min-w-0 items-center gap-8">
      <Code>{value}</Code>
      <CopyButton value={value} label={label} size="xs" />
    </span>
  );
}

export function AgentsPage() {
  const login = `kaeso login ${instanceOrigin()}`;
  const agents = useQuery(agentsQuery);
  const cat = useQuery(agentCatalogueQuery);
  const grantable = useQuery(grantableQuery);
  const list = agents.data ?? [];
  return (
    <SettingsPage
      title={t("account.agents", "Agents")}
      context={t("account.title", "Account")}
      description={t("account.agentsHint", "Manage the access you give Kaeso CLI and MCP clients.")}
    >
      <Section spacing="settings">
        <SettingsGroup>
          <SettingsRow
            title={t("account.mcpServer", "MCP server")}
            description={<CopySnippet value={mcpUrl()} label={t("account.copyMcpUrl", "Copy the MCP server address")} />}
            control={<ConnectClients />}
          />
          <SettingsRow
            title={t("account.cli", "Sign in with Kaeso CLI")}
            description={<CopySnippet value={login} label={t("account.copyCliLogin", "Copy the CLI sign-in command")} />}
          />
        </SettingsGroup>
      </Section>
      {agents.isError ? (
        <LoadFailed query={agents} title={t("account.agentsFailed", "Your agents couldn't load")} />
      ) : agents.isPending ? (
        <SettingsLoading rows={2} />
      ) : list.length === 0 ? (
        <Empty
          icon={icons.agent}
          title={t("account.noAgents", "No agents yet")}
          description={t("account.noAgentsHint", "Sign in from Kaeso CLI or connect an MCP client to see it here.")}
        />
      ) : (
        <Section spacing="settings">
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
        </Section>
      )}
    </SettingsPage>
  );
}
