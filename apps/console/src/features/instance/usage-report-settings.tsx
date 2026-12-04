import { useQuery } from "@tanstack/react-query";
import { Button, CodeBlock, Link, Section, SettingsGroup, SettingsRow, Status, Switch } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { UsageReportView } from "~/api/generated/types";
import { usageReportQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { docsPage } from "~/format/docs";
import { LoadFailed } from "~/features/org/load-failed";
import { SettingsLoading } from "~/shell/settings-page";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";

export const USAGE_REPORT_DOCS = "/self-hosting/usage-report";

export function reportHost(view: Pick<UsageReportView, "destination">): string {
  if (!view.destination) return "update.kaeso.app";
  try {
    return new URL(view.destination).host;
  } catch {
    return "update.kaeso.app";
  }
}

export function reportJson(view: Pick<UsageReportView, "next">): string {
  return JSON.stringify(view.next, null, 2);
}

function stoppedText(stoppedBy: string): string {
  switch (stoppedBy) {
    case "config":
      return t("instance.usageReport.offInConfig", "Off in the gateway's configuration (KAESO_USAGE_REPORT).");
    case "update_checks":
      return t("instance.usageReport.offWithChecks", "Off while release checks are off in the gateway's configuration.");
    default:
      return t("instance.usageReport.offForGitHub", "Off: the release list comes from GitHub, which takes no reports.");
  }
}

function switchText(r: UsageReportView): string {
  if (r.stopped_by) return stoppedText(r.stopped_by);
  if (!r.enabled) return t("instance.usageReport.offHint", "Nothing is sent.");
  return r.next_at
    ? t("instance.usageReport.nextHint", "Next {date}, after a release check; never names, addresses or content.", {
        date: formatDate(r.next_at, { time: true }),
      })
    : t("instance.usageReport.onHint", "Once a day, after a release check; never names, addresses or content.");
}

export function UsageReportSettings() {
  const report = useQuery(usageReportQuery);
  const r = report.data;
  return (
    <Section
      spacing="settings"
      title={t("instance.usageReport.title", "Anonymous usage report")}
      description={t("instance.usageReport.hint", "Tells Kaeso's maintainers which versions are still in use.")}
      actions={
        <Link href={docsPage(USAGE_REPORT_DOCS)} external variant="quiet">
          {t("instance.usageReport.docs", "What's sent")}
        </Link>
      }
    >
      {report.isError && !r ? (
        <LoadFailed query={report} title={t("instance.usageReport.failed", "The usage report couldn't load")} />
      ) : !r ? (
        <SettingsLoading rows={2} />
      ) : (
        <UsageReportRows r={r} />
      )}
    </Section>
  );
}

function UsageReportRows({ r }: { r: UsageReportView }) {
  const save = useApiMutation({
    mutationFn: async (enabled: boolean) => data(await api.PATCH("/platform/v1/instance/usage-report", { body: { enabled } })),
    invalidates: [["instance", "usage-report"]],
    onSuccess: (v) =>
      toast.success(
        v.enabled
          ? t("instance.usageReport.turnedOn", "Kaeso sends the usage report once a day")
          : t("instance.usageReport.turnedOff", "Kaeso no longer sends a usage report"),
      ),
  });
  const renew = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/usage-report/install-id")),
    invalidates: [["instance", "usage-report"]],
    onSuccess: () => toast.success(t("instance.usageReport.newIdSaved", "New install id saved")),
  });
  const on = save.isPending && save.variables !== undefined ? save.variables : r.enabled;
  const stopped = r.stopped_by !== null;
  return (
    <div className="flex flex-col gap-16">
      <SettingsGroup>
        <SettingsRow
          title={t("instance.usageReport.send", "Send the usage report")}
          description={switchText(r)}
          control={
            <Switch
              aria-label={t("instance.usageReport.send", "Send the usage report")}
              checked={on && !stopped}
              disabled={stopped || save.isPending}
              {...(r.stopped_by ? { disabledReason: stoppedText(r.stopped_by) } : {})}
              onCheckedChange={(next) => save.mutate(next)}
            />
          }
        />
        <SettingsRow
          title={t("instance.usageReport.lastSent", "Last sent")}
          {...(r.last_error ? { description: t("instance.usageReport.lastFailed", "The last report wasn't taken: {error}", { error: r.last_error }) } : {})}
          control={
            <Status tone={r.last_error ? "warning" : r.last_sent_at ? "success" : "neutral"}>
              {r.last_sent_at ? formatDate(r.last_sent_at, { time: true }) : t("instance.usageReport.never", "Not yet")}
            </Status>
          }
        />
        <SettingsRow
          title={t("instance.usageReport.installId", "Install id")}
          description={t("instance.usageReport.installIdHint", "Random and tied to nothing; a new one breaks the link.")}
          control={
            <Button size="sm" disabled={renew.isPending} onClick={() => renew.mutate()}>
              {t("instance.usageReport.newId", "New install id")}
            </Button>
          }
        />
      </SettingsGroup>
      <CodeBlock
        title={t("instance.usageReport.preview", "What Kaeso sends {host} next", { host: reportHost(r) })}
        lang="json"
        code={reportJson(r)}
        collapseAfter={0}
        wrap="phone"
      />
    </div>
  );
}
