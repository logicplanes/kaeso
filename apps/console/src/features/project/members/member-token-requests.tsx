import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Empty, List, Section } from "@logicplanes/kaeso-ui";
import { formatRelative } from "@logicplanes/kaeso-ui/format";
import { newestLogsQuery } from "~/api/queries/logs";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { useProjectRights } from "~/auth/rights";
import { useRequestLogs } from "~/auth/session";
import { LoadFailed } from "~/features/org/load-failed";
import { t } from "~/i18n";

export function MemberTokenRequests({ org, project, user }: { org: string; project: string; user: string }) {
  const navigate = useNavigate();
  const rights = useProjectRights(org, project);
  const logsOn = useRequestLogs();
  const enabled = logsOn && rights.has("keys.all.view") && rights.has("logs.metadata.view");
  const tokens = useQuery({ ...modelTokensQuery(org, project), enabled });
  const show = enabled && !!tokens.data?.items.length;
  const member = `user:${user}`;
  const logs = useQuery({
    ...newestLogsQuery(org, project, { member, identity_provider_tokens: true }, undefined, 5),
    enabled: show,
  });
  if (!show) return null;

  const rows = logs.data?.rows ?? [];
  const title = t("project.members.tokenRequests", "Recent identity provider requests");
  return (
    <Section title={title} spacing="none">
      {logs.isError ? (
        <LoadFailed size="compact" query={logs} title={t("project.members.tokenRequestsFailed", "The token requests couldn't load")} />
      ) : (
        <List
          aria-label={title}
          loading={logs.isPending}
          items={rows.map((row) => ({
            id: row.id,
            title: tokens.data?.items.find((token) => token.id === row.key_id)?.name ?? row.requested_model,
            subtitle: row.requested_model,
            date: formatRelative(row.started_at),
          }))}
          onOpen={({ id }) => {
            const key = rows.find((row) => row.id === id)?.key_id;
            void navigate({
              to: "/orgs/$org/projects/$project/logs",
              params: { org, project },
              search: { member, ...(key ? { key } : {}), log: id },
            });
          }}
          empty={<Empty size="compact" title={t("project.members.noTokenRequests", "No token requests in the past 24 hours.")} />}
        />
      )}
    </Section>
  );
}
