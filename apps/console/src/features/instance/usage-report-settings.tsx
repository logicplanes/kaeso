import { formatDate } from "@logicplanes/kaeso-ui/format";
import { api, data } from "~/api/client";
import type { UsageReportView } from "~/api/generated/types";
import { usageReportQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";
import { SavedSwitch } from "~/kaeso/saved-switch";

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

const onInConfig = () => t("instance.usageReport.onInConfig", "On in the gateway's configuration (KAESO_USAGE_REPORT=on).");

export function reportText(r: UsageReportView): string {
  if (r.stopped_by) return stoppedText(r.stopped_by);
  if (!r.sending) return t("instance.usageReport.offHint", "Nothing is sent until an instance admin turns it on.");
  if (r.config === true) return onInConfig();
  return r.next_at
    ? t("instance.usageReport.nextHint", "Next {date}, after a release check; never names, addresses or content.", {
        date: formatDate(r.next_at, { time: true }),
      })
    : t("instance.usageReport.onHint", "Once a day, after a release check; never names, addresses or content.");
}

export function UsageReportSwitch({ r }: { r: UsageReportView }) {
  const save = useApiMutation({
    mutationFn: async (enabled: boolean) => data(await api.PATCH("/platform/v1/instance/usage-report", { body: { enabled } })),
    answers: usageReportQuery,
    invalidates: [["instance", "usage-report"]],
    onSuccess: (v) =>
      toast.success(
        v.enabled
          ? t("instance.usageReport.turnedOn", "Kaeso sends the usage report once a day")
          : t("instance.usageReport.turnedOff", "Kaeso doesn't send the usage report"),
      ),
  });
  const stopped = r.stopped_by !== null;
  const byConfig = r.config === true && !stopped;
  return (
    <SavedSwitch
      aria-label={t("instance.usageReport.title", "Anonymous usage report")}
      checked={byConfig || (r.enabled && !stopped)}
      disabled={stopped || byConfig}
      {...(r.stopped_by ? { disabledReason: stoppedText(r.stopped_by) } : byConfig ? { disabledReason: onInConfig() } : {})}
      save={(next) => save.mutateAsync(next)}
    />
  );
}
