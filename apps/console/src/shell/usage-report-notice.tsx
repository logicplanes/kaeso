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
      toast.success(
        enabled
          ? t("instance.usageReport.turnedOn", "Kaeso sends the usage report once a day")
          : t("instance.usageReport.turnedOff", "Kaeso doesn't send the usage report"),
      );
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
        title={t("shell.usageReport.title", "Send Kaeso an anonymous usage report?")}
        description={t("shell.usageReport.description", "Nothing is sent unless you agree.")}
        footer={
          <>
            <Link className="mr-auto" href={docsPage(USAGE_REPORT_DOCS)} external>
              {t("instance.usageReport.docs", "What's sent")}
            </Link>
            {/* Two answers of the same weight, neither picked for you: consent has to be a free choice. */}
            <Button disabled={saving !== null} onClick={() => void choose(false)}>
              {t("shell.usageReport.decline", "Don't send")}
            </Button>
            <Button disabled={saving !== null} onClick={() => void choose(true)}>
              {t("shell.usageReport.agree", "Send the report")}
            </Button>
          </>
        }
      >
        <div className="flex flex-col gap-16">
          <Text>
            {t(
              "shell.usageReport.text",
              "If you agree, Kaeso tells {host} once a day which version runs here and roughly how much it's used, so its maintainers know which versions are still in use. It never sends an id, names, addresses, models, keys or content.",
              { host: reportHost(r) },
            )}
          </Text>
          <CodeBlock title={t("shell.usageReport.preview", "This is all it would send")} lang="json" code={reportJson(r)} collapseAfter={0} wrap="phone" />
          <Text variant="small" tone="secondary">
            {t("shell.usageReport.later", "Until an instance admin chooses, nothing is sent. You can change the choice any time under Instance › Updates.")}
          </Text>
        </div>
      </Dialog>
    </DialogScope>
  );
}
