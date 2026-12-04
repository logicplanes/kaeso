import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Button, CodeBlock, Dialog, DialogScope, Link, Text } from "@logicplanes/kaeso-ui";
import { api, data } from "~/api/client";
import { usageReportQuery } from "~/api/queries/instance";
import { sessionQuery } from "~/auth/session";
import { docsPage } from "~/format/docs";
import { reportHost, reportJson, USAGE_REPORT_DOCS } from "~/features/instance/usage-report-settings";
import { toast } from "~/shell/toast";
import { t } from "~/i18n";

export default function UsageReportNotice({ onClose }: { onClose: () => void }) {
  const queryClient = useQueryClient();
  const [open, setOpen] = useState(true);
  const report = useQuery(usageReportQuery);
  const [saving, setSaving] = useState<boolean | null>(null);
  const close = () => {
    setOpen(false);
    onClose();
  };
  const choose = async (enabled: boolean) => {
    setSaving(enabled);
    try {
      data(await api.PATCH("/platform/v1/instance/usage-report", { body: { enabled } }));
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: usageReportQuery.queryKey }),
        queryClient.invalidateQueries({ queryKey: sessionQuery.queryKey }),
      ]);
      if (!enabled) toast.success(t("instance.usageReport.turnedOff", "Kaeso no longer sends a usage report"));
      close();
    } catch {
      toast.error(t("shell.usageReport.failed", "Your choice couldn't be saved; try again."));
      setSaving(null);
    }
  };
  const r = report.data;
  if (!r) return null;
  return (
    <DialogScope open={open}>
      <Dialog
        open={open}
        onOpenChange={(next) => !next && close()}
        size="md"
        title={t("shell.usageReport.title", "Kaeso now sends an anonymous usage report")}
        description={t("shell.usageReport.description", "You choose whether it stays on")}
        footer={
          <>
            <Link className="mr-auto" href={docsPage(USAGE_REPORT_DOCS)} external>
              {t("instance.usageReport.docs", "What's sent")}
            </Link>
            <Button disabled={saving !== null} onClick={() => void choose(false)}>
              {t("shell.usageReport.turnOff", "Turn it off")}
            </Button>
            <Button variant="primary" disabled={saving !== null} onClick={() => void choose(true)}>
              {t("shell.usageReport.keep", "Keep it on")}
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-16">
          <Text>
            {t(
              "shell.usageReport.text",
              "Once a day, Kaeso tells {host} which version runs here and roughly how much it's used, so its maintainers know which versions are still in use. It never sends names, addresses, models, keys or content.",
              { host: reportHost(r) },
            )}
          </Text>
          <CodeBlock title={t("shell.usageReport.preview", "This is all it sends")} lang="json" code={reportJson(r)} collapseAfter={0} wrap="phone" />
          <Text variant="small" tone="secondary">
            {t("shell.usageReport.later", "Until you choose, nothing goes out for a week. You can change it any time under Instance › Updates.")}
          </Text>
        </div>
      </Dialog>
    </DialogScope>
  );
}
