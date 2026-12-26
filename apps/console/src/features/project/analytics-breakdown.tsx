import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ModelLabel, ProviderBadge, Text, Tooltip } from "@logicplanes/kaeso-ui";
import type { UsageRow } from "~/api/generated/types";
import { modelTokensQuery } from "~/api/queries/model-tokens";
import { keyLogFilter, useSourceNames } from "./sources/names";
import { ReportedBy } from "./sources/reported-by";
import { NameOnItsWay } from "~/kaeso/by-id";
import { partyText, type PartyRef } from "~/kaeso/party";
import { useProviders } from "~/kaeso/providers";
import { bucketLabel, lastDay, type Granularity } from "~/format/buckets";
import { nameLines, sortUsage } from "~/kaeso/usage-table";
import { UsageTable } from "~/kaeso/usage-rows";
import { useOrgMoney } from "~/kaeso/org-money";
import { GroupBy } from "~/kaeso/group-by";
import { useRequestLogs } from "~/auth/session";
import { keyLabel, serviceAccountName, useKeysById, useParties } from "./keys/party";
import { isTimelineBy, type AnalyticsSearch } from "~/kaeso/overview/views";
import { useRowChanges } from "~/kaeso/overview/row-changes";
import { BreakdownLead, breakdownMetrics } from "~/kaeso/overview/breakdown-lead";
import type { Overview } from "~/kaeso/overview/data";
import type { MetricId } from "~/kaeso/overview/metrics";
import { useProjectRights } from "~/auth/rights";
import { clientLabel } from "~/format/clients";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";
import { common } from "~/i18n/common";

type By = NonNullable<AnalyticsSearch["by"]>;

const byOptions = (g: Granularity, clients: boolean, sources: boolean): { value: By; label: string }[] => [
  { value: "day", label: t("project.overview.byTime", "{granularity, select, week {By week} month {By month} other {By day}}", { granularity: g }) },
  { value: "model", label: t("project.overview.byModel", "By model") },
  { value: "key", label: t("project.overview.byKey", "By key") },
  { value: "member", label: t("project.overview.byMember", "By member") },
  { value: "route", label: t("project.overview.byRoute", "By route") },
  ...(clients
    ? [
        { value: "client" as const, label: t("project.overview.byClient", "By client") },
        { value: "repository" as const, label: t("project.overview.byRepository", "By repository") },
        { value: "branch" as const, label: t("project.overview.byBranch", "By branch") },
      ]
    : []),
  ...(sources ? [{ value: "source" as const, label: t("project.overview.bySource", "By source") }] : []),
];
const timeHeader = (g: Granularity) => t("project.overview.time", "{granularity, select, week {Week} month {Month} other {Day}}", { granularity: g });

// The timeline names a branch as `repository:branch` (git refuses `:` in a branch's name), a branch
// sent without its repository as `:branch`, and requests without one with an empty key.
const workspaceKey = (key: string, by: "repository" | "branch") =>
  !key ? t("project.overview.noRepository", "None named") : by === "branch" ? key.replace(/^:/, "").replace(/:(?=[^:]*$)/, " · ") : key;
function branchFilter(key: string, period: { from: string; to: string }): Record<string, string> | undefined {
  const at = key.lastIndexOf(":");
  if (at < 0) return undefined;
  const branch = key.slice(at + 1);
  return at > 0 ? { ...period, repository: key.slice(0, at), branch } : { ...period, branch };
}

export function Breakdown({
  o,
  initial,
  org,
  project,
  from,
  to,
  clients = false,
  rows,
  by,
  granularity = "day",
  withYear = false,
  showCost,
  modelName,
  loading,
  failed,
  onRetry,
  onByChange,
}: {
  o: Overview;
  /** The metric the address names. */
  initial?: MetricId | undefined;
  org: string;
  project: string;
  /** The period's first and last UTC day, which the rows count and their requests are found in. */
  from: string;
  to: string;
  /** Whether usage can be broken down by client: the hourly timeline covers the period. */
  clients?: boolean | undefined;
  rows: UsageRow[];
  by: NonNullable<AnalyticsSearch["by"]>;
  granularity?: Granularity | undefined;
  withYear?: boolean | undefined;
  showCost: boolean;
  modelName: (key: string, kpmrName?: string | null) => string;
  loading: boolean;
  failed: boolean;
  onRetry: () => void;
  onByChange: (by: NonNullable<AnalyticsSearch["by"]>) => void;
}) {
  const rights = useProjectRights(org, project);
  const logs = useRequestLogs() && rights.has("logs.metadata.view");
  const [picked, setMetric] = useState<MetricId>(initial ?? "requests");
  const metric = breakdownMetrics(o).includes(picked) ? picked : "requests";
  const providers = useProviders(org);
  const money = useOrgMoney(org);
  const phone = usePhone();
  const keys = useKeysById(org, project, by === "key");
  const modelTokens = useQuery({ ...modelTokensQuery(org, project), enabled: by === "key" && rights.has("keys.all.view") });
  const parties = useParties(org, project);
  const sources = useSourceNames(org, project);
  const isKey = (id: string) => id !== "playground" && !id.startsWith("source:") && !modelTokens.data?.items.some((token) => token.id === id);
  const keyName = (id: string, find = keys.find) => {
    if (id === "playground") return t("project.overview.playground", "Playground");
    if (id.startsWith("source:")) return sources.asKey(id.slice(7));
    const token = modelTokens.data?.items.find((x) => x.id === id);
    if (token) return token.name;
    const key = find(id);
    return key ? keyLabel(key) : id;
  };
  const waiting = !failed && (loading || (by === "key" && (modelTokens.isLoading || sources.loading)) || (by === "source" && sources.loading));
  const ranked = waiting ? [] : [...rows].sort((a, b) => b.requests - a.requests);
  const sorted = by === "day" ? [...ranked].sort((a, b) => b.key.localeCompare(a.key)) : sortUsage(ranked, [{ id: metric, desc: true }]);
  const memberOf = (key: string) => {
    const [kind, id = ""] = key.split(":");
    return { kind: kind === "service_account" ? "service_account" : "user", id };
  };
  const waits = (r: UsageRow): boolean =>
    by === "key" ? isKey(r.key) && keys.find(r.key) === undefined : by === "member" && !!parties.label(memberOf(r.key)).waits;
  const labelText = (r: UsageRow, names = { key: keys.find, party: (p: PartyRef) => partyText(parties.label(p)) }): string => {
    if (by === "day") return bucketLabel(r.key, granularity, withYear);
    if (by === "model") return modelName(r.key, r.name);
    if (by === "key") return keyName(r.key, names.key);
    if (by === "route") return routeText(r.key, providers.name);
    if (by === "client") return clientLabel(r.key);
    if (by === "repository" || by === "branch") return workspaceKey(r.key, by);
    if (by === "source") return r.key === "gateway" ? t("project.overview.gateway", "Gateway") : sources.name(r.key);
    const m = memberOf(r.key);
    const name = names.party(m);
    return m.kind === "service_account" ? serviceAccountName(name) : name;
  };
  // The request log for what a row counts, in the period's UTC days; none for what the log
  // can't filter by, such as a route that wasn't recorded.
  const logHref = (r: UsageRow, failed = false): string | undefined => {
    const period = { from, to };
    const filter = ((): Record<string, string> | undefined => {
      if (by === "day") return { from: r.key < from ? from : r.key, to: lastDay(r.key, granularity) > to ? to : lastDay(r.key, granularity) };
      if (by === "model") {
        const [provider = "", ...rest] = r.key.split("/");
        return rest.length ? { ...period, model: rest.join("/"), provider } : undefined;
      }
      if (by === "key") return { ...period, ...keyLogFilter(r.key) };
      // The gateway's own requests are the API's and the Playground's, which the log filters apart.
      if (by === "source") return r.key === "gateway" ? undefined : { ...period, source_id: r.key };
      if (by === "route") {
        const [ingress = "", egress = "", provider = ""] = r.key.split(":");
        return ingress ? { ...period, ingress, egress, provider } : undefined;
      }
      // Requests without a user agent name no client to filter by.
      if (by === "client") return r.key ? { ...period, client: r.key } : undefined;
      if (by === "repository") return r.key ? { ...period, repository: r.key } : undefined;
      if (by === "branch") return branchFilter(r.key, period);
      const m = memberOf(r.key);
      return { ...period, member: `${m.kind === "service_account" ? "sa" : "user"}:${m.id}` };
    })();
    return (
      filter && `/orgs/${org}/projects/${project}/logs?${new URLSearchParams({ ...filter, utc: "true", ...(failed ? { failed: "true" } : {}) }).toString()}`
    );
  };
  const label = (r: UsageRow, lines = nameLines(phone)) => {
    if (waits(r)) return <NameOnItsWay />;
    if (by === "day") return <Text tabular>{bucketLabel(r.key, granularity, withYear)}</Text>;
    if (by === "model") {
      const [provider = "", ...rest] = r.key.split("/");
      const model = rest.join("/");
      const name = modelName(r.key, r.name);
      if (!model) return <Text tone="secondary">{name}</Text>;
      return (
        <ModelLabel
          className="max-w-full"
          provider={provider}
          providerName={providers.name(provider)}
          model={model}
          mark={!!provider && !!lines.truncate}
          wrap={!lines.truncate}
          {...(name !== model ? { name } : {})}
        />
      );
    }
    if (by === "key") return <Text {...lines}>{keyName(r.key)}</Text>;
    if (by === "source") return r.key === "gateway" ? <Text>{t("project.overview.gateway", "Gateway")}</Text> : <ReportedBy source={sources.source(r.key)} />;
    if (by === "route") return <RouteLabel route={r.key} providerName={providers.name} />;
    // The branch leads, as a narrow column cuts the end; its repository goes under it.
    if (by === "branch" && r.key) {
      const at = r.key.lastIndexOf(":");
      const repository = r.key.slice(0, Math.max(at, 0));
      return (
        <span className="flex min-w-0 flex-col">
          <Text truncate>{r.key.slice(at + 1)}</Text>
          {repository && (
            <Text truncate variant="small" tone="secondary">
              {repository}
            </Text>
          )}
        </span>
      );
    }
    if (by === "repository" || by === "branch")
      return (
        <Text {...lines} tone={r.key ? undefined : "secondary"}>
          {workspaceKey(r.key, by)}
        </Text>
      );
    if (by === "client")
      return (
        <Text {...lines} tone={r.key ? undefined : "secondary"}>
          {clientLabel(r.key)}
        </Text>
      );
    return <Text {...lines}>{labelText(r)}</Text>;
  };
  // One line, as the ranking's rows are; the table under it has room for a second.
  const rankLabel = (r: UsageRow) => {
    if (by === "model" || waits(r)) return label(r, nameLines(false));
    const provider = by === "route" ? r.key.split(":")[2] : undefined;
    return (
      <>
        {provider && <RouteProvider provider={provider} name={providers.name(provider)} />}
        <span className="min-w-0 truncate">{by === "route" ? routeFormats(r.key) : labelText(r)}</span>
      </>
    );
  };
  const header =
    by === "day"
      ? timeHeader(granularity)
      : by === "model"
        ? common.model()
        : by === "key"
          ? t("project.overview.key", "Key")
          : by === "route"
            ? t("project.overview.route", "Route")
            : by === "client"
              ? t("project.overview.client", "Client")
              : by === "repository"
                ? t("project.overview.repository", "Repository")
                : by === "branch"
                  ? t("project.overview.branch", "Branch")
                  : by === "source"
                    ? t("project.overview.source", "Source")
                    : t("project.overview.member", "Member");
  // By the hour behind a client, a repository or a branch, the days before would be too long a read; a day is held against none.
  const compared = by !== "day" && !isTimelineBy(by);
  const changes = useRowChanges(o.comparison, compared ? by : "day", compared);
  const loadNames = async (all: UsageRow[]) => {
    const [key, party] = await Promise.all([
      keys.load(by === "key" ? all.map((r) => r.key).filter(isKey) : []),
      parties.load(by === "member" ? all.map((r) => memberOf(r.key)) : []),
    ]);
    return (r: UsageRow) => labelText(r, { key, party });
  };
  return (
    <>
      <div className="mb-12 flex min-w-0">
        <GroupBy
          label={t("project.overview.groupBy", "Group by")}
          value={by}
          onChange={onByChange}
          options={byOptions(granularity, clients, rights.has("sources.view"))}
        />
      </div>
      <BreakdownLead
        o={o}
        by={by}
        metric={metric}
        onMetric={setMetric}
        rows={{ data: ranked, label: rankLabel, href: logs ? logHref : undefined, loading: waiting, failed, onRetry }}
      />
      <UsageTable
        aria-label={t("project.overview.usageBreakdown", "Usage breakdown")}
        heading={header}
        rows={sorted}
        name={label}
        nameText={by === "day" ? (r) => r.key : labelText}
        loadNames={loadNames}
        changes={compared && o.compare ? changes : undefined}
        shares={by !== "day"}
        cached={by === "route"}
        tall={by === "route" || by === "branch"}
        showCost={showCost}
        money={money}
        metric={metric}
        href={logs ? logHref : undefined}
        file={`usage-${by}-${from}-${to}.csv`}
        cacheFirst
        loading={waiting}
        failed={failed}
        onRetry={onRetry}
      />
    </>
  );
}

const SHORT_DIALECTS: Record<string, string> = {
  anthropic_messages: "Messages",
  openai_chat: "Chat",
  openai_responses: "Responses",
  openai_embeddings: "Embeddings",
  gemini: "Gemini",
  gemini_embeddings: "Gemini Embeddings",
  openai_images: "Images",
  openai_speech: "Speech",
  openai_transcriptions: "Transcriptions",
  openai_videos: "Videos",
  elevenlabs: "ElevenLabs",
  minimax_images: "MiniMax Images",
  minimax_speech: "MiniMax Speech",
  minimax_videos: "MiniMax Videos",
  xai_videos: "SpaceX Videos",
  zai_videos: "Z.ai Videos",
  openrouter_videos: "OpenRouter Videos",
  veo: "Veo",
  gemini_interactions: "Gemini Interactions",
  dashscope: "DashScope",
  deepgram: "Deepgram",
  openai_decisions: "Decisions",
  system_one: "System One",
  gemini_decisions: "Gemini Decisions",
  cohere_rerank: "Rerank",
  voyage_rerank: "Voyage Rerank",
  jina_rerank: "Jina Rerank",
  fal: "fal",
  replicate: "Replicate",
  cartesia: "Cartesia",
  assemblyai: "AssemblyAI",
};
const shortDialectLabel = (d: string) => SHORT_DIALECTS[d] ?? d;

function routeFormats(route: string): string {
  const [ingress = "", egress = ""] = route.split(":");
  if (!ingress) return t("project.overview.routeNotRecorded", "Route not recorded");
  return egress ? `${shortDialectLabel(ingress)} → ${shortDialectLabel(egress)}` : shortDialectLabel(ingress);
}

// A route as text, for the download: its formats and provider, or that it wasn't recorded.
function routeText(route: string, providerName: (id: string) => string): string {
  const [ingress, , provider = ""] = route.split(":");
  return ingress && provider ? `${routeFormats(route)} (${providerName(provider)})` : routeFormats(route);
}

function RouteProvider({ provider, name }: { provider: string; name: string }) {
  return (
    <Tooltip content={name}>
      <span className="flex shrink-0">
        <ProviderBadge provider={provider} name={name} size="sm" />
      </span>
    </Tooltip>
  );
}

function RouteLabel({ route, providerName }: { route: string; providerName: (id: string) => string }) {
  const [ingress = "", egress = "", provider = ""] = route.split(":");
  return (
    <span className="flex min-w-0 items-center gap-8">
      {provider && <RouteProvider provider={provider} name={providerName(provider)} />}
      {ingress ? (
        <span className="flex min-w-0 flex-col">
          <Text truncate>{shortDialectLabel(ingress)}</Text>
          {egress && (
            <Text variant="caption" tone="tertiary" truncate>
              {`→ ${shortDialectLabel(egress)}`}
            </Text>
          )}
        </span>
      ) : (
        <Text tone="secondary">{t("project.overview.routeNotRecorded", "Route not recorded")}</Text>
      )}
    </span>
  );
}
