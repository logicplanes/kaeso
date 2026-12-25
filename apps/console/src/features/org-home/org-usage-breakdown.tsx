import { useCallback, useState, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Avatar, Badge, Link, ModelLabel, ProviderBadge, Text } from "@logicplanes/kaeso-ui";
import type { ProjectView, UsageRow } from "~/api/generated/types";
import { orgMemberByIdQuery } from "~/api/queries/by-id";
import { orgUsageQuery } from "~/api/queries/usage";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { useOrgRights, useSession } from "~/auth/session";
import { useOrgServiceAccounts } from "~/features/org/party";
import { NameOnItsWay, useById } from "~/kaeso/by-id";
import { useProviders } from "~/kaeso/providers";
import { projectPath } from "~/shell/pages";
import { usePhone } from "~/shell/use-phone";
import { nameLines, sortUsage } from "~/kaeso/usage-table";
import { UsageTable } from "~/kaeso/usage-rows";
import { useRowChanges } from "~/kaeso/overview/row-changes";
import { TWO_LINES } from "~/kaeso/two-lines";
import { useOrgMoney } from "~/kaeso/org-money";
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
  const [picked, setMetric] = useState<MetricId>(initial ?? "requests");
  const metric = breakdownMetrics(o).includes(picked) ? picked : "requests";
  const ranked = loading ? [] : [...(usage.data ?? [])].sort((a, b) => b.requests - a.requests || a.key.localeCompare(b.key));
  const rows = sortUsage(ranked, [{ id: metric, desc: true }]);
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

  const changes = useRowChanges(o.comparison, by);
  const loadNames = async (all: UsageRow[]) => {
    const ids = (kind: string) => all.flatMap((r) => (by === "member" && r.key.startsWith(`${kind}:`) ? [r.key.slice(kind.length + 1)] : []));
    const [member, account] = await Promise.all([members.load(ids("user")), accounts.load(ids("service_account"))]);
    return (r: UsageRow) => labelText(r, { member, account });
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
        onMetric={setMetric}
        rows={{
          data: ranked,
          label: rankLabel,
          href: by === "project" ? projectHref : undefined,
          loading,
          failed: usage.isError,
          onRetry: () => void usage.refetch(),
        }}
      />
      <UsageTable
        aria-label={t("orgHome.usageBreakdown", "Usage breakdown")}
        heading={heading(by)}
        rows={rows}
        name={label}
        nameText={labelText}
        loadNames={loadNames}
        changes={o.compare ? changes : undefined}
        showCost={showCost}
        money={money}
        metric={metric}
        // The whole row opens the project, so a phone gets a row-high target instead of the name's line.
        href={by === "project" ? projectHref : undefined}
        file={`usage-${by}-${from}-${to}.csv`}
        loading={loading}
        failed={usage.isError}
        onRetry={() => void usage.refetch()}
      />
    </>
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
