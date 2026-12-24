import { useCallback, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { Avatar, Badge, Button, DataTable, Empty, Link, ModelLabel, ProviderBadge, Section, Text, col, icons, type SortingState } from "@logicplanes/kaeso-ui";
import { formatNumber, formatTokens } from "@logicplanes/kaeso-ui/format";
import type { ProjectView, UsageRow } from "~/api/generated/types";
import { orgMemberByIdQuery } from "~/api/queries/by-id";
import { orgUsageQuery } from "~/api/queries/usage";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { useOrgRights, useSession } from "~/auth/session";
import { useOrgServiceAccounts } from "~/features/org/party";
import { NameOnItsWay, useById } from "~/kaeso/by-id";
import { useProviders } from "~/kaeso/providers";
import { totalTokens } from "~/kaeso/tokens";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import { costWidth, PHONE_NAME_MIN_WIDTH, UsageCost, widest } from "~/kaeso/media-usage";
import { costColumns, saveCsv, sortUsage, sortsUsage, usageCsv, usagePriority, nameLines } from "~/kaeso/usage-table";
import { TWO_LINES } from "~/kaeso/two-lines";
import { useOrgMoney } from "~/kaeso/org-money";
import { columnWidth } from "~/format/text-width";
import { GroupBy } from "~/kaeso/group-by";
import { BreakdownLead, breakdownMetrics } from "~/kaeso/overview/breakdown-lead";
import type { Overview } from "~/kaeso/overview/data";
import type { MetricId } from "~/kaeso/overview/metrics";
import { ProjectPicture } from "~/kaeso/project-picture";
import { t } from "~/i18n";

export type OrgBreakdown = "project" | "model" | "member" | "billed_to";

const options = (): { value: OrgBreakdown; label: string }[] => [
  { value: "project", label: t("orgHome.byProject", "By project") },
  { value: "model", label: t("orgHome.byModel", "By model") },
  { value: "member", label: t("orgHome.byMember", "By member") },
  { value: "billed_to", label: t("orgHome.byBilledTo", "By key that paid") },
];
const heading = (by: OrgBreakdown) =>
  by === "project"
    ? t("common.project", "Project")
    : by === "model"
      ? t("common.model", "Model")
      : by === "billed_to"
        ? t("orgHome.billedTo", "Billed to")
        : t("orgHome.member", "Member");

const NOTABLE_ERROR_RATE = 0.05;
const LABEL_WIDTH = 200;
const LABEL_MIN_WIDTH = 120;
const REQUESTS_WIDTH = 104;
const ERRORS_WIDTH = 112;
const NUMBER_WIDTH = 88;
const VALUE_MAX = 168;

export function OrgUsageBreakdown({
  o,
  initial,
  org,
  from,
  to,
  by,
  onByChange,
  projects,
  showCost,
  ready = true,
}: {
  o: Overview;
  /** The metric the address names. */
  initial?: MetricId | undefined;
  org: string;
  from: string;
  to: string;
  by: OrgBreakdown;
  onByChange: (by: OrgBreakdown) => void;
  projects: ProjectView[] | undefined;
  showCost: boolean;
  ready?: boolean | undefined;
}) {
  const session = useSession();
  const navigate = useNavigate();
  const phone = usePhone();
  const rights = useOrgRights(org);
  const providers = useProviders(org);
  const money = useOrgMoney(org);
  const usage = useQuery({ ...orgUsageQuery(org, from, to, by), enabled: ready });
  const members = useById(
    useCallback((id: string) => orgMemberByIdQuery(org, id), [org]),
    by === "member" && rights.has("members.view"),
  );
  const accounts = useOrgServiceAccounts(org, by === "member");
  const keys = useQuery({ ...orgCredentialsQuery(org), enabled: by === "billed_to" && rights.has("provider_credentials.view") });
  const paidBy = (id: string) => keys.data?.find((k) => k.id === id);
  const loading = usage.isPending || (by === "project" && !projects) || (by === "billed_to" && keys.isLoading);
  const [sorting, setSorting] = useState<SortingState>([]);
  const [picked, setMetric] = useState<MetricId>(initial ?? "requests");
  const metric = breakdownMetrics(o).includes(picked) ? picked : "requests";
  const ranked = loading ? [] : [...(usage.data ?? [])].sort((a, b) => b.requests - a.requests || a.key.localeCompare(b.key));
  const rows = sortUsage(sortUsage(ranked, [{ id: metric, desc: true }]), sorting);
  // A row as text, for the ranking and, once every name is in, for the download.
  const labelText = (r: UsageRow, find = { member: members.find, account: accounts.find }): string => {
    if (by === "project") return projects?.find((x) => x.id === r.key)?.name ?? r.key;
    if (by === "model") return r.key.includes("/") ? r.key : t("orgHome.noModel", "No model");
    if (by === "billed_to")
      return r.key === "none" ? t("orgHome.noProviderSent", "No provider") : (paidBy(r.key)?.name ?? t("orgHome.removedKey", "Removed key"));
    const [kind, id = r.key] = r.key.split(":");
    if (kind === "service_account") return find.account(id)?.name ?? t("orgHome.serviceAccount", "Service account");
    return find.member(id)?.user.name ?? t("orgHome.formerMember", "Former member");
  };

  const label = (r: UsageRow, lines = nameLines(phone)) => {
    if (by === "project") {
      const p = projects?.find((x) => x.id === r.key);
      if (!p) return <Id value={r.key} />;
      return (
        <span className="flex min-w-0 items-center gap-8">
          {!phone && <ProjectPicture org={org} project={p} />}
          <Link href={projectPath(org, p.id)} className={phone ? TWO_LINES : "min-w-0 truncate"}>
            {p.name}
          </Link>
          {p.archived_at && <Badge>{t("common.archived", "Archived")}</Badge>}
        </span>
      );
    }
    if (by === "model") {
      const [provider = "", ...rest] = r.key.split("/");
      const model = rest.join("/");
      if (!model) return <Text tone="secondary">{t("orgHome.noModel", "No model")}</Text>;
      return (
        <ModelLabel
          provider={provider}
          providerName={providers.name(provider)}
          model={model}
          mark={!!provider && !!lines.truncate}
          wrap={!lines.truncate}
          {...(r.name && r.name !== model ? { name: r.name } : {})}
        />
      );
    }
    if (by === "billed_to") {
      if (r.key === "none") return <Text tone="secondary">{t("orgHome.noProviderSent", "No provider")}</Text>;
      const k = paidBy(r.key);
      if (!k) return <Pair phone={phone} main={<Text tone="secondary">{t("orgHome.removedKey", "Removed key")}</Text>} sub={<Id value={r.key} />} />;
      return (
        <span className="flex min-w-0 items-center gap-8">
          <ProviderBadge provider={k.provider} name={providers.name(k.provider)} />
          <Text {...lines}>{k.name}</Text>
        </span>
      );
    }
    const [kind, id = r.key] = r.key.split(":");
    if (kind === "service_account") {
      const found = accounts.find(id);
      if (found === undefined) return <NameOnItsWay />;
      const project = found && projects?.find((p) => p.id === found.project_id);
      return (
        <Pair
          phone={phone}
          main={<Text truncate>{found?.name ?? t("orgHome.serviceAccount", "Service account")}</Text>}
          sub={
            project ? (
              <Text variant={phone ? "caption" : "small"} tone={phone ? "tertiary" : "secondary"} truncate>
                {t("orgHome.serviceAccountIn", "Service account in {project}", { project: project.name })}
              </Text>
            ) : (
              <Id value={id} />
            )
          }
        />
      );
    }
    const m = members.find(id);
    if (m === undefined) return <NameOnItsWay />;
    if (!m)
      return (
        <Pair
          phone={phone}
          main={
            <Text tone="secondary">
              {rights.has("members.view") && !members.failed(id) ? t("orgHome.formerMember", "Former member") : t("orgHome.member", "Member")}
            </Text>
          }
          sub={<Id value={id} />}
        />
      );
    return (
      <span className="flex min-w-0 items-center gap-8">
        {!phone && <Avatar name={m.user.name} size={20} decorative {...(m.user.avatar_url ? { src: m.user.avatar_url } : {})} />}
        <Text {...lines}>{m.user.id === session.user.id ? t("orgHome.nameYou", "{name} (you)", { name: m.user.name }) : m.user.name}</Text>
      </span>
    );
  };

  // One line, as the ranking's rows are; the table under it has room for a second.
  const rankLabel = (r: UsageRow) => {
    if (by === "model") return label(r, nameLines(false));
    const project = by === "project" ? projects?.find((p) => p.id === r.key) : undefined;
    const paid = by === "billed_to" ? paidBy(r.key) : undefined;
    const id = r.key.split(":")[1] ?? "";
    const who = by !== "member" ? null : r.key.startsWith("service_account:") ? accounts.find(id) : members.find(id);
    if (who === undefined) return <NameOnItsWay />;
    const member = who && "user" in who ? who.user : undefined;
    return (
      <>
        {project && <ProjectPicture org={org} project={project} />}
        {paid && <ProviderBadge provider={paid.provider} name={providers.name(paid.provider)} />}
        {member && <Avatar name={member.name} size={20} decorative {...(member.avatar_url ? { src: member.avatar_url } : {})} />}
        <span className="min-w-0 truncate">{labelText(r)}</span>
      </>
    );
  };
  const projectHref = (r: UsageRow) => (projects?.some((p) => p.id === r.key) ? projectPath(org, r.key) : undefined);

  const columns = [
    col.custom(
      { id: "key", header: heading(by), size: LABEL_WIDTH, minWidth: phone ? PHONE_NAME_MIN_WIDTH : LABEL_MIN_WIDTH, priority: 1, grow: true },
      (r: UsageRow) => r.key,
      (_v, r) => label(r),
    ),
    col.custom(
      {
        id: "requests",
        header: t("common.requests", "Requests"),
        size: fit(t("common.requests", "Requests"), [widest.count(), ...rows.map((r) => formatNumber(r.requests))], phone ? NUMBER_WIDTH : REQUESTS_WIDTH),
        priority: usagePriority("requests", metric, phone),
      },
      (r: UsageRow) => r.requests,
      (v: number) => <Text tabular>{formatNumber(v)}</Text>,
      { align: "end" },
    ),
    col.custom(
      {
        id: "errors",
        header: t("orgHome.errors", "Errors"),
        size: phone
          ? fit(
              t("orgHome.errors", "Errors"),
              rows.map((r) => formatNumber(r.errors)),
              NUMBER_WIDTH,
            )
          : fit(t("orgHome.errors", "Errors"), [errorsText(WIDEST_ERRORS), ...rows.map(errorsText)], ERRORS_WIDTH),
        priority: usagePriority("errors", metric, phone),
        tone: (r: UsageRow) => (notable(r) ? "danger" : undefined),
      },
      (r: UsageRow) => r.errors,
      // A phone has room for the count alone; with the rate beside it the column would be the first to go.
      (_v, r) =>
        phone ? (
          <Text tone="inherit" tabular>
            {formatNumber(r.errors)}
          </Text>
        ) : (
          <Errors errors={r.errors} requests={r.requests} />
        ),
      { align: "end" },
    ),
    col.custom(
      {
        id: "tokens",
        header: t("common.tokens", "Tokens"),
        size: fit(t("common.tokens", "Tokens"), [widest.tokens(), ...rows.map((r) => formatTokens(totalTokens(r)))], NUMBER_WIDTH),
        priority: usagePriority("tokens", metric, phone),
      },
      (r: UsageRow) => totalTokens(r),
      (v: number) => <Text tabular>{formatTokens(v)}</Text>,
      { align: "end" },
    ),
    ...(showCost
      ? [
          col.custom(
            {
              id: "cost",
              header: t("common.cost", "Cost"),
              size: fit(t("common.cost", "Cost"), [widest.money(money), ...rows.map((r) => money.period(r.converted_cost))], costWidth(NUMBER_WIDTH, phone)),
              priority: 1,
            },
            (r: UsageRow) => r.converted_cost ?? "",
            (_v: string, r: UsageRow) => <UsageCost row={r} money={money} />,
            { align: "end" },
          ),
        ]
      : []),
  ].map((c) => ({ ...c, enableSorting: sortsUsage(String(c.id)), enableResizing: false }));
  const download = async () => {
    const ids = (kind: string) => rows.flatMap((r) => (by === "member" && r.key.startsWith(`${kind}:`) ? [r.key.slice(kind.length + 1)] : []));
    const [member, account] = await Promise.all([members.load(ids("user")), accounts.load(ids("service_account"))]);
    saveCsv(
      `usage-${by}-${from}-${to}.csv`,
      usageCsv(
        [
          { header: heading(by), value: (r) => labelText(r, { member, account }) },
          { header: t("orgHome.id", "Id"), value: (r) => r.key },
          { header: t("common.requests", "Requests"), value: (r) => r.requests },
          { header: t("orgHome.errors", "Errors"), value: (r) => r.errors },
          { header: t("common.tokens", "Tokens"), value: (r) => totalTokens(r) },
          ...(showCost ? costColumns(money) : []),
        ],
        rows,
      ),
    );
  };

  return (
    <>
      <div className="mb-12 flex min-w-0">
        <GroupBy label={t("orgHome.groupBy", "Group by")} value={by} onChange={onByChange} options={options()} />
      </div>
      <BreakdownLead
        o={o}
        by={by}
        metric={metric}
        onMetric={(next) => {
          setMetric(next);
          // A phone's table swaps its count for the chosen one: it can't stay sorted by a column that left.
          if (phone) setSorting([]);
        }}
        rows={{
          data: ranked,
          label: rankLabel,
          href: by === "project" ? projectHref : undefined,
          loading,
          failed: usage.isError,
          onRetry: () => void usage.refetch(),
        }}
      />
      <Section
        title={t("orgHome.breakdown", "Breakdown")}
        description={
          showCost
            ? t("orgHome.breakdownHintCost", "Requests, errors, tokens and cost in the period")
            : t("orgHome.breakdownHint", "Requests, errors and tokens in the period")
        }
        actions={
          <Button size="sm" variant="ghost" leadingIcon={icons.download} disabled={rows.length === 0} onClick={() => void download()}>
            {t("orgHome.downloadCsv", "Download CSV")}
          </Button>
        }
      >
        <DataTable
          aria-label={t("orgHome.usageBreakdown", "Usage breakdown")}
          data={rows}
          columns={columns}
          getRowId={(r) => r.key}
          sorting={sorting}
          onSortingChange={setSorting}
          manualSorting
          // The whole row opens the project, so a phone gets a row-high target instead of the name's line.
          {...(by === "project"
            ? {
                onRowClick: (r: UsageRow) => {
                  const href = projectHref(r);
                  if (href) void navigate({ href });
                },
              }
            : {})}
          loading={loading}
          error={usage.isError}
          onRetry={() => void usage.refetch()}
          empty={<Empty size="compact" title={t("orgHome.noRequests", "No requests in this period")} />}
        />
      </Section>
    </>
  );
}

const errorRate = (r: Pick<UsageRow, "errors" | "requests">) => {
  const rate = r.requests ? r.errors / r.requests : 0;
  return formatNumber(rate, rate === 1 ? { style: "percent" } : { style: "percent", minimumFractionDigits: 1, maximumFractionDigits: 1 });
};
// The errors cell as text, to size its column: the rate and the count beside it.
const errorsText = (r: Pick<UsageRow, "errors" | "requests">) => (r.errors === 0 ? "0" : `${errorRate(r)} ${formatNumber(r.errors)}`);
// The widest errors cell the column is sized for, whatever rows are in view.
const WIDEST_ERRORS = { errors: 9_999, requests: 99_999 };
const fit = (header: string, values: string[], min: number) => columnWidth(header, values, { min, max: VALUE_MAX });

const notable = (r: UsageRow) => r.errors > 0 && r.requests > 0 && r.errors / r.requests >= NOTABLE_ERROR_RATE;

function Errors({ errors, requests }: { errors: number; requests: number }) {
  if (errors === 0) return <Text tone="tertiary">0</Text>;
  return (
    <span className="inline-flex items-baseline gap-6">
      <Text variant="small" tone="tertiary" tabular>
        {errorRate({ errors, requests })}
      </Text>
      <Text tone="inherit" tabular>
        {formatNumber(errors)}
      </Text>
    </span>
  );
}

/** A row's name with what tells it apart: beside it, or under it on a phone, where the column is too narrow for both. */
function Pair({ phone, main, sub }: { phone: boolean; main: ReactNode; sub: ReactNode }) {
  return (
    <span className={phone ? "flex min-w-0 flex-col" : "flex min-w-0 items-center gap-8"}>
      {main}
      {sub}
    </span>
  );
}

function Id({ value }: { value: string }) {
  return (
    <Text mono variant="small" tone="secondary" truncate>
      {value}
    </Text>
  );
}
