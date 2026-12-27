import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Avatar, Button, CellInset, DashboardCell, ModelLabel, RankList, StatusCode, Text, wholeShares, type RankItem } from "@logicplanes/kaeso-ui";
import { formatNumber, formatPercent, formatRelative } from "@logicplanes/kaeso-ui/format";
import { timeTaken } from "~/format/time-taken";
import type { LogView } from "~/api/generated/types";
import { allKeysQuery } from "~/api/queries/keys";
import { limitsQuery, monthSpendBudget } from "~/api/queries/limits";
import { latestLogsQuery } from "~/api/queries/latest-logs";
import { projectMembersQuery } from "~/api/queries/members";
import { catalogueQuery } from "~/api/queries/models";
import { LoadFailed } from "~/features/org/load-failed";
import { useProjectRights } from "~/auth/rights";
import { useRequestLogs, useSession } from "~/auth/session";
import { t } from "~/i18n";
import { grantLabel } from "~/kaeso/grant";
import { CellEmpty } from "~/kaeso/overview/cell-empty";
import type { Home } from "~/kaeso/overview/home";
import { Limit } from "~/kaeso/overview/limit";
import { METRICS, rankedBy } from "~/kaeso/overview/metrics";
import { RecentChanges } from "~/kaeso/overview/recent-changes";
import { cellSpan } from "~/kaeso/overview/spans";
import { useProviders } from "~/kaeso/providers";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import { keyLabel, usePartyName } from "./keys/party";
import { livePace } from "./live-pace";
import { useSourceNames } from "./sources/names";

const ROWS = 5;

type CellProps = { org: string; project: string; home: Home; latest: number; className: string };

/** `latest` is how many of the newest requests are as tall as the figures beside them. */
export function ProjectGlance({ org, project, home, narrow, latest }: Omit<CellProps, "className"> & { narrow: boolean }) {
  const rights = useProjectRights(org, project);
  const logsOn = useRequestLogs() && rights.has("logs.metadata.view");
  const shown = [
    { id: "latest", Cell: LiveCell, can: logsOn },
    { id: "models", Cell: ModelsCell, can: rights.has("models.view") },
    { id: "keys", Cell: KeysCell, can: rights.has("keys.all.view") },
    { id: "limits", Cell: LimitsCell, can: rights.has("limits.view") },
    { id: "members", Cell: MembersCell, can: rights.has("project.members.view") },
    { id: "changes", Cell: ChangesCell, can: rights.has("project.audit_log.view") },
  ].filter((c) => c.can);
  // The first one someone may see leads, beside the figures.
  return shown.map(({ id, Cell }, i) => (
    <Cell
      key={id}
      org={org}
      project={project}
      home={home}
      latest={latest}
      className={i === 0 ? (narrow ? "@dashboard-3:col-span-1" : "@dashboard-3:col-span-2") : cellSpan(i - 1, shown.length - 1)}
    />
  ));
}

function ModelsCell({ org, project, home, className }: CellProps) {
  const rights = useProjectRights(org, project);
  const providers = useProviders(org);
  const navigate = useNavigate();
  const base = projectPath(org, project);
  const m = METRICS[home.metric];
  const models = useQuery(catalogueQuery(org, project));
  const usage = home.ranking;
  const rows = new Map((usage.data ?? []).map((r) => [r.key, r]));
  const shares = new Map(wholeShares([...rows.values()].map(m.rank)).map((share, i) => [[...rows.keys()][i], share]));
  const sorted = (models.data ?? [])
    .map((model) => {
      const row = rows.get(`${model.provider}/${model.model_id}`);
      return { model, amount: row ? m.rank(row) : 0 };
    })
    .sort((a, b) => b.amount - a.amount || a.model.model_id.localeCompare(b.model.model_id));
  return (
    <DashboardCell
      className={className}
      title={models.data?.length === 0 ? t("common.models", "Models") : rankedBy("model", home.metric)}
      href={home.link({ view: "models", metric: home.metric })}
      actions={
        models.data?.length !== 0 ? (
          <Button size="sm" variant="quiet" href={`${base}/models`}>
            {t("project.home.manage", "Manage")}
          </Button>
        ) : (
          rights.has("models.manage") && (
            <Button size="sm" variant="quiet" href={`${base}/models?add=true`}>
              {t("project.home.addModelsAction", "Add models")}
            </Button>
          )
        )
      }
    >
      {/* Ranked by the period's usage, the rows wait for those too: drawn with the catalogue alone they came in its
          order and slid into place when the usage landed. */}
      {models.data?.length === 0 ? (
        <CellEmpty>{t("project.home.noModelsHint", "No models yet; apps may call only the ones listed here")}</CellEmpty>
      ) : (
        <RankList
          aria-label={t("common.models", "Models")}
          loading={models.isPending || usage.isPending}
          error={models.isError}
          onRetry={models.refetch}
          items={sorted.slice(0, ROWS).map(({ model, amount }) => ({
            id: `${model.provider}/${model.model_id}`,
            label: (
              <ModelLabel
                className="min-w-0"
                provider={model.provider}
                providerName={providers.name(model.provider)}
                model={model.model_id}
                {...(model.effective.display_name && model.effective.display_name !== model.model_id ? { name: model.effective.display_name } : {})}
              />
            ),
            ...(usage.data
              ? {
                  share: amount,
                  value: home.metric === "errors" ? formatNumber(amount) : (shares.get(`${model.provider}/${model.model_id}`) ?? formatPercent(0, 0)),
                }
              : { value: "—" }),
          }))}
          rows={ROWS}
          onOpen={(id) => void navigate({ href: `${base}/models?provider=${encodeURIComponent(id.slice(0, id.indexOf("/")))}` })}
        />
      )}
    </DashboardCell>
  );
}

function KeysCell({ org, project, home, className }: CellProps) {
  const rights = useProjectRights(org, project);
  const navigate = useNavigate();
  const base = projectPath(org, project);
  const keys = useQuery(allKeysQuery(org, project));
  // The keys the page behind opens on: a switched-off or expired one is not among them.
  const list = (keys.data ?? []).filter((k) => k.state === "active").sort((a, b) => (b.last_used_at ?? "").localeCompare(a.last_used_at ?? ""));
  const none = keys.data?.length === 0;
  return (
    <DashboardCell
      className={className}
      title={
        list.length
          ? t("project.home.keys", "{count, plural, one {# API key} other {# API keys}}", { count: list.length })
          : t("shell.page.apiKeys", "API keys")
      }
      href={home.link({ view: "keys", metric: home.metric })}
      actions={
        !none ? (
          <Button size="sm" variant="quiet" href={`${base}/keys`}>
            {t("project.home.manage", "Manage")}
          </Button>
        ) : (
          (rights.has("keys.own.create") || rights.has("keys.all.create")) && (
            <Button size="sm" variant="quiet" href={`${base}/keys?create=true`}>
              {t("project.home.createKeyAction", "Create key")}
            </Button>
          )
        )
      }
    >
      {none ? (
        <CellEmpty>{t("project.home.noKeysHint", "No API key yet; apps send one with every request")}</CellEmpty>
      ) : keys.data && !list.length ? (
        <CellEmpty>{t("project.home.noActiveKeys", "No active API key")}</CellEmpty>
      ) : (
        <RankList
          aria-label={t("shell.page.apiKeys", "API keys")}
          loading={keys.isPending}
          error={keys.isError}
          onRetry={keys.refetch}
          items={list.slice(0, ROWS).map((k) => ({
            id: k.id,
            label: <span className="min-w-0 truncate">{keyLabel(k)}</span>,
            secondary: k.last_used_at ? formatRelative(k.last_used_at) : t("project.home.neverUsed", "Never used"),
          }))}
          rows={ROWS}
          onOpen={(id) => void navigate({ href: `${base}/keys?key=${encodeURIComponent(id)}` })}
        />
      )}
    </DashboardCell>
  );
}

function MembersCell({ org, project, home, className }: CellProps) {
  const session = useSession();
  const navigate = useNavigate();
  const base = projectPath(org, project);
  const members = useQuery(projectMembersQuery(org, project));
  const list = members.data ?? [];
  return (
    <DashboardCell
      className={className}
      title={t("project.home.members", "{count, plural, one {# member} other {# members}}", { count: list.length })}
      href={home.link({ view: "members", metric: home.metric })}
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
        items={list.slice(0, ROWS).map((m) => ({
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

function LimitsCell({ org, project, className }: CellProps) {
  const rights = useProjectRights(org, project);
  const base = projectPath(org, project);
  const limits = useQuery(limitsQuery(org, project, { level: "project" }));
  const above = rights.has("costs.view") ? monthSpendBudget(limits.data) : undefined;
  const list = (limits.data ?? []).filter((l) => l !== above);
  const none = !!limits.data && list.length === 0;
  return (
    <DashboardCell
      className={className}
      title={t("project.overview.limits", "Limits")}
      actions={
        none && rights.has("limits.manage") ? (
          <Button size="sm" variant="quiet" href={`${base}/limits?add=true`}>
            {t("project.home.addLimit", "Add limit")}
          </Button>
        ) : (
          <Button size="sm" variant="quiet" href={`${base}/limits`}>
            {t("project.home.manage", "Manage")}
          </Button>
        )
      }
    >
      {limits.isPending ? (
        <RankList aria-label={t("project.overview.limits", "Limits")} items={[]} loading rows={2} />
      ) : none ? (
        <CellEmpty>
          {above
            ? t("project.overview.noOtherLimits", "No other project limits. Keys and members can still have their own.")
            : t("project.overview.noLimits", "No project limits. Keys and members can still have their own.")}
        </CellEmpty>
      ) : (
        <CellInset>
          {limits.isError ? (
            <LoadFailed size="compact" query={limits} title={t("project.overview.limitsFailed", "The limits couldn't load")} />
          ) : (
            <div className="flex flex-col gap-20">
              {list.map((l) => (
                <Limit key={l.id} limit={l} />
              ))}
            </div>
          )}
        </CellInset>
      )}
    </DashboardCell>
  );
}

function LiveCell({ org, project, home, latest, className }: CellProps) {
  const [pace] = useState(livePace);
  const navigate = useNavigate();
  const base = projectPath(org, project);
  const logs = useQuery({ ...latestLogsQuery(org, project), refetchInterval: pace });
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
  const rows = (logs.data ?? []).slice(0, latest);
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
          <Text variant="small" tone="secondary" truncate>
            {sentWith(l)}
          </Text>
        )}
      </>
    ),
    secondary: formatRelative(l.started_at),
    ...(phone ? {} : { value: l.duration_ms == null ? "—" : timeTaken(l.duration_ms) }),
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
          <LoadFailed size="compact" query={logs} title={t("project.home.latestFailed", "The latest requests couldn't load")} />
        </CellInset>
      ) : logs.data && rows.length === 0 ? (
        <CellEmpty>
          {home.never
            ? t("project.home.noRequests", "No requests yet; they show here as they arrive")
            : t("project.home.noneLately", "No requests in the last 30 days")}
        </CellEmpty>
      ) : (
        <RankList
          fill
          aria-label={t("project.home.latest", "Latest requests")}
          items={items}
          loading={logs.isPending}
          rows={latest}
          onOpen={(id) => void navigate({ href: `${base}/logs?log=${encodeURIComponent(id)}` })}
        />
      )}
    </DashboardCell>
  );
}

function ChangesCell({ org, project, className }: CellProps) {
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
