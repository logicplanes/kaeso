import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { ProviderBadge, Text } from "@logicplanes/kaeso-ui";
import type { UsageRow } from "~/api/generated/types";
import { orgCredentialsQuery } from "~/api/queries/credentials";
import { orgUsageQuery } from "~/api/queries/usage";
import { useOrgRights } from "~/auth/session";
import { t } from "~/i18n";
import { BreakdownLead, breakdownMetrics } from "~/kaeso/overview/breakdown-lead";
import type { Overview } from "~/kaeso/overview/data";
import type { MetricId } from "~/kaeso/overview/metrics";
import { useOnce } from "~/kaeso/overview/parts";
import { useRowChanges } from "~/kaeso/overview/row-changes";
import { useProviders } from "~/kaeso/providers";
import { UsageTable } from "~/kaeso/usage-rows";
import { nameLines, sortUsage } from "~/kaeso/usage-table";
import { usePhone } from "~/shell/use-phone";

/** An organization's usage by the provider key each request was last sent with, which is the one that paid. */
export function OrgKeyUsage({ o, initial, org, ready }: { o: Overview; initial?: MetricId | undefined; org: string; ready: boolean }) {
  const phone = usePhone();
  const providers = useProviders(org);
  const usage = useQuery({ ...orgUsageQuery(org, o.from, o.to, "billed_to"), enabled: ready });
  const keys = useQuery({ ...orgCredentialsQuery(org), enabled: useOrgRights(org).has("provider_credentials.view") });
  const changes = useRowChanges(o.comparison, "billed_to");
  const [picked, setMetric] = useState<MetricId>(initial ?? "requests");
  const metric = breakdownMetrics(o).includes(picked) ? picked : "requests";
  const loading = usage.isPending || keys.isLoading;
  const ranked = loading ? [] : [...(usage.data ?? [])].sort((a, b) => b.requests - a.requests || a.key.localeCompare(b.key));
  const paidBy = (r: UsageRow) => keys.data?.find((k) => k.id === r.key);
  const nameText = (r: UsageRow) =>
    r.key === "none" ? t("orgHome.noProviderSent", "No provider") : (paidBy(r)?.name ?? t("orgHome.removedKey", "Removed key"));
  const label = (r: UsageRow, lines = nameLines(phone)) => {
    const key = paidBy(r);
    if (key)
      return (
        <span className="flex min-w-0 items-center gap-8">
          <ProviderBadge provider={key.provider} name={providers.name(key.provider)} />
          <Text {...lines}>{key.name}</Text>
        </span>
      );
    const name = <Text tone="secondary">{nameText(r)}</Text>;
    // A removed key has only its id left to tell it from another.
    return r.key === "none" ? (
      name
    ) : (
      <span className={phone ? "flex min-w-0 flex-col" : "flex min-w-0 items-center gap-8"}>
        {name}
        <Text mono variant="small" tone="secondary" truncate>
          {r.key}
        </Text>
      </span>
    );
  };
  // The ranking over the table is as long as its rows, which nobody knows before they are in.
  const listed = useOnce(!loading);
  const rows = { loading, failed: usage.isError, onRetry: () => void usage.refetch() };
  return (
    <>
      <BreakdownLead o={o} by="billed_to" metric={metric} onMetric={setMetric} rows={{ ...rows, data: ranked, label: (r) => label(r, nameLines(false)) }} />
      {listed && (
        <UsageTable
          {...rows}
          aria-label={t("kaeso.analytics.tableLabel", "{dimension} in the period", { dimension: t("orgHome.providerKeys", "Provider keys") })}
          heading={t("orgHome.providerKeys", "Provider keys")}
          rows={sortUsage(ranked, [{ id: metric, desc: true }])}
          name={(r) => label(r)}
          nameText={nameText}
          loadNames={() => Promise.resolve(nameText)}
          changes={o.compare ? changes : undefined}
          showCost={o.showCost}
          money={o.money}
          metric={metric}
          file={`usage-billed_to-${o.from}-${o.to}.csv`}
        />
      )}
    </>
  );
}
