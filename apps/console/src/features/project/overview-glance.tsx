import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Avatar, Button, CellInset, Dashboard, DashboardCell, ModelLabel, RankList, StatusCode, Text, type RankItem } from "@logicplanes/kaeso-ui";
import { formatDuration, formatPercent, formatRelative } from "@logicplanes/kaeso-ui/format";
import type { LogView } from "~/api/generated/types";
import { allKeysQuery } from "~/api/queries/keys";
import { limitsQuery, monthSpendBudget } from "~/api/queries/limits";
import { newestLogsQuery } from "~/api/queries/logs";
import { projectMembersQuery } from "~/api/queries/members";
import { catalogueQuery } from "~/api/queries/models";
import { projectUsageQuery } from "~/api/queries/usage";
import { LoadFailed } from "~/features/org/load-failed";
import { useProjectRights } from "~/auth/rights";
import { useRequestLogs, useSession } from "~/auth/session";
import { shiftDay, utcDay } from "~/format/period";
import { t } from "~/i18n";
import { grantLabel } from "~/kaeso/grant";
import { Limit } from "~/kaeso/overview/limit";
import { RecentChanges } from "~/kaeso/overview/recent-changes";
import { useProviders } from "~/kaeso/providers";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import { keyLabel, usePartyName } from "./keys/party";
import { useSourceNames } from "./sources/names";

const LIVE_EVERY = 5_000;
const FEED_ROWS = 7;

export function ProjectGlance({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const logsOn = useRequestLogs() && rights.has("logs.metadata.view");
  const audit = rights.has("project.audit_log.view");
  return (
    <div className="mt-48">
      <Dashboard aria-label={t("project.home.label", "This project at a glance")} columns={3} surface="cards">
        {logsOn && <LiveCell org={org} project={project} className={rights.has("limits.view") ? "@dashboard-3:col-span-2" : "@dashboard-3:col-span-3"} />}
        <LimitsCell org={org} project={project} className={logsOn ? "@dashboard-3:col-span-1" : "@dashboard-3:col-span-3"} />
        <ModelsCell org={org} project={project} />
        <KeysCell org={org} project={project} />
        <MembersCell org={org} project={project} />
        {audit && <ChangesCell org={org} project={project} className="@dashboard-3:col-span-3" />}
      </Dashboard>
    </div>
  );
}

const SHARE_DAYS = 14;

function ModelsCell({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const providers = useProviders(org);
  const navigate = useNavigate();
  const base = projectPath(org, project);
  const today = utcDay(new Date());
  const models = useQuery({ ...catalogueQuery(org, project), enabled: rights.has("models.view") });
  const usage = useQuery(projectUsageQuery(org, project, shiftDay(today, -(SHARE_DAYS - 1)), today, "model"));
  if (!rights.has("models.view")) return null;
  const list = models.data ?? [];
  const used = (m: (typeof list)[number]) => usage.data?.find((r) => r.key === `${m.provider}/${m.model_id}`)?.requests ?? 0;
  const total = list.reduce((a, m) => a + used(m), 0) || 1;
  const sorted = [...list].sort((a, b) => used(b) - used(a) || a.model_id.localeCompare(b.model_id));
  return (
    <DashboardCell
      className="@dashboard-3:col-span-1"
      title={t("project.home.models", "{count, plural, one {# model} other {# models}}", { count: list.length })}
      href={`${base}/analytics/models`}
      actions={
        <Button size="sm" variant="quiet" href={`${base}/models`}>
          {t("project.home.manage", "Manage")}
        </Button>
      }
    >
      {/* Ranked by the period's requests, the rows wait for those too: drawn with the catalogue alone they came in its
          order and slid into place when the usage landed. */}
      <RankList
        aria-label={t("common.models", "Models")}
        loading={models.isPending || usage.isPending}
        error={models.isError}
        onRetry={models.refetch}
        items={sorted.slice(0, 5).map((m) => ({
          id: `${m.provider}/${m.model_id}`,
          label: (
            <ModelLabel
              className="min-w-0"
              provider={m.provider}
              providerName={providers.name(m.provider)}
              model={m.model_id}
              {...(m.effective.display_name && m.effective.display_name !== m.model_id ? { name: m.effective.display_name } : {})}
            />
          ),
          ...(usage.data ? { share: used(m) / total, value: formatPercent(used(m) / total, 0) } : {}),
        }))}
        empty={t("project.home.noModels", "No models yet")}
        onOpen={(id) => void navigate({ href: `${base}/models?provider=${encodeURIComponent(id.slice(0, id.indexOf("/")))}` })}
      />
    </DashboardCell>
  );
}

function KeysCell({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const navigate = useNavigate();
  const base = projectPath(org, project);
  const keys = useQuery({ ...allKeysQuery(org, project), enabled: rights.has("keys.all.view") });
  if (!rights.has("keys.all.view")) return null;
  const list = [...(keys.data ?? [])].sort((a, b) => (b.last_used_at ?? "").localeCompare(a.last_used_at ?? ""));
  return (
    <DashboardCell
      className="@dashboard-3:col-span-1"
      title={t("project.home.keys", "{count, plural, one {# API key} other {# API keys}}", { count: list.length })}
      href={`${base}/analytics/keys`}
      actions={
        <Button size="sm" variant="quiet" href={`${base}/keys`}>
          {t("project.home.manage", "Manage")}
        </Button>
      }
    >
      <RankList
        aria-label={t("shell.page.apiKeys", "API keys")}
        loading={keys.isPending}
        error={keys.isError}
        onRetry={keys.refetch}
        items={list.slice(0, 5).map((k) => ({
          id: k.id,
          label: <span className="min-w-0 truncate">{keyLabel(k)}</span>,
          secondary: k.last_used_at ? formatRelative(k.last_used_at) : t("project.home.neverUsed", "Never used"),
        }))}
        empty={t("project.home.noKeys", "No API keys yet")}
        onOpen={(id) => void navigate({ href: `${base}/keys?key=${encodeURIComponent(id)}` })}
      />
    </DashboardCell>
  );
}

function MembersCell({ org, project }: { org: string; project: string }) {
  const rights = useProjectRights(org, project);
  const session = useSession();
  const navigate = useNavigate();
  const base = projectPath(org, project);
  const members = useQuery({ ...projectMembersQuery(org, project), enabled: rights.has("project.members.view") });
  if (!rights.has("project.members.view")) return null;
  const list = members.data ?? [];
  return (
    <DashboardCell
      className="@dashboard-3:col-span-1"
      title={t("project.home.members", "{count, plural, one {# member} other {# members}}", { count: list.length })}
      href={`${base}/analytics/members`}
      actions={
        <Button size="sm" variant="quiet" href={`${base}/members`}>
          {t("project.home.manage", "Manage")}
        </Button>
      }
    >
      <RankList
        aria-label={t("common.members", "Members")}
        loading={members.isPending}
        error={members.isError}
        onRetry={members.refetch}
        items={list.slice(0, 5).map((m) => ({
          id: m.user.id,
          label: (
            <>
              <Avatar name={m.user.name} size={20} decorative {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} />
              <span className="min-w-0 truncate">
                {m.user.id === session.user.id ? t("orgHome.nameYou", "{name} (you)", { name: m.user.name }) : m.user.name}
              </span>
            </>
          ),
          secondary: grantLabel(m.grant),
        }))}
        empty={t("project.home.noMembers", "No members yet")}
        onOpen={() => void navigate({ href: `${base}/members` })}
      />
    </DashboardCell>
  );
}

function LimitsCell({ org, project, className }: { org: string; project: string; className: string }) {
  const rights = useProjectRights(org, project);
  const base = projectPath(org, project);
  const limits = useQuery({ ...limitsQuery(org, project, { level: "project" }), enabled: rights.has("limits.view") });
  if (!rights.has("limits.view")) return null;
  const above = rights.has("costs.view") ? monthSpendBudget(limits.data) : undefined;
  const list = (limits.data ?? []).filter((l) => l !== above);
  return (
    <DashboardCell
      className={className}
      title={t("project.overview.limits", "Limits")}
      actions={
        <Button size="sm" variant="quiet" href={`${base}/limits`}>
          {t("project.home.manage", "Manage")}
        </Button>
      }
    >
      <CellInset>
        <div className="flex flex-col gap-20">
          {limits.isError ? (
            <LoadFailed size="sm" query={limits} title={t("project.overview.limitsFailed", "The limits couldn't load")} />
          ) : !limits.isPending && list.length === 0 ? (
            <Text variant="small" tone="secondary">
              {above
                ? t("project.overview.noOtherLimits", "No other project limits. Keys and members can still have their own.")
                : t("project.overview.noLimits", "No project limits. Keys and members can still have their own.")}
            </Text>
          ) : (
            list.map((l) => <Limit key={l.id} limit={l} />)
          )}
        </div>
      </CellInset>
    </DashboardCell>
  );
}

function LiveCell({ org, project, className }: { org: string; project: string; className: string }) {
  const navigate = useNavigate();
  const base = projectPath(org, project);
  // It asks again every few seconds, so only for the rows it shows.
  const logs = useQuery({ ...newestLogsQuery(org, project, {}, undefined, FEED_ROWS), refetchInterval: LIVE_EVERY });
  const keys = useQuery(allKeysQuery(org, project, { include_archived: true }));
  const rights = useProjectRights(org, project);
  const providers = useProviders(org);
  const phone = usePhone();
  const models = useQuery({ ...catalogueQuery(org, project), enabled: rights.has("models.view") });
  const modelOf = (provider: string, model: string, asked: string) => {
    if (!provider || !model) return <span className="min-w-0 truncate">{asked}</span>;
    const name = models.data?.find((m) => m.provider === provider && m.model_id === model)?.effective.display_name;
    return (
      <ModelLabel className="min-w-0" provider={provider} providerName={providers.name(provider)} model={model} {...(name && name !== model ? { name } : {})} />
    );
  };
  const rows = (logs.data?.rows ?? []).slice(0, FEED_ROWS);
  const sources = useSourceNames(org, project, !phone && rows.some((l) => !!l.source_id));
  // Neither a Playground request nor a reported one has a key, so the source field tells them apart.
  const sentWith = (l: LogView) => {
    if (l.source_id) return sources.loading ? "" : sources.asKey(l.source_id);
    if (l.source === "playground") return t("project.overview.playground", "Playground");
    const k = l.key_id ? keys.data?.find((x) => x.id === l.key_id) : undefined;
    return k ? keyLabel(k) : "";
  };
  const items: RankItem[] = rows.map((l) => ({
    id: l.id,
    label: (
      <>
        <StatusCode code={l.status} />
        {modelOf(l.provider, l.model, l.requested_model)}
        {!phone && (
          <Text variant="small" tone="tertiary" truncate>
            {sentWith(l)}
          </Text>
        )}
      </>
    ),
    secondary: formatRelative(l.started_at),
    ...(phone ? {} : { value: l.duration_ms == null ? "—" : formatDuration(l.duration_ms) }),
  }));
  return (
    <DashboardCell
      className={className}
      title={t("project.home.latest", "Latest requests")}
      actions={
        <Button size="sm" variant="quiet" href={`${base}/logs`}>
          {t("project.home.requestLogs", "Request logs")}
        </Button>
      }
    >
      {logs.isError ? (
        <CellInset>
          <LoadFailed size="sm" query={logs} title={t("project.home.latestFailed", "The latest requests couldn't load")} />
        </CellInset>
      ) : (
        <RankList
          aria-label={t("project.home.latest", "Latest requests")}
          items={items}
          loading={logs.isPending}
          rows={FEED_ROWS}
          empty={t("project.home.noRequests", "No requests yet; they show here as they arrive")}
          onOpen={(id) => void navigate({ href: `${base}/logs?log=${encodeURIComponent(id)}` })}
        />
      )}
    </DashboardCell>
  );
}

function ChangesCell({ org, project, className }: { org: string; project: string; className: string }) {
  const partyName = usePartyName(org, project);
  const base = projectPath(org, project);
  return (
    <DashboardCell
      className={className}
      title={t("kaeso.home.recentChanges", "Recent changes")}
      actions={
        <Button size="sm" variant="quiet" href={`${base}/audit-log`}>
          {t("project.home.auditLog", "Audit log")}
        </Button>
      }
    >
      <RecentChanges
        scope={{ org, project }}
        href={`${base}/audit-log`}
        actorName={(e) => partyName({ kind: e.actor.kind === "service_account" ? "service_account" : "user", id: e.actor.id })}
      />
    </DashboardCell>
  );
}
