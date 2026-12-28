import { CodeBlock, KeyValue, Link, Sheet, Text } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { InstanceFeedbackView, UsageReportView } from "~/api/generated/types";
import { docsPage } from "~/format/docs";
import { t } from "~/i18n";
import { USAGE_REPORT_DOCS, reportHost, reportJson } from "./usage-report";

const FEEDBACK_DOCS = "/self-hosting/feedback";

/** The report word for word, where it goes and when it last went. */
export function UsageReportSheet({ r, open, onOpenChange }: { r: UsageReportView; open: boolean; onOpenChange: (open: boolean) => void }) {
  const when = (at: string | null | undefined) => (at ? formatDate(at, { time: true }) : null);
  return (
    <Sheet open={open} onOpenChange={onOpenChange} title={t("instance.usageReport.title", "Anonymous usage report")}>
      <div className="flex flex-col gap-24">
        <Text>{t("instance.usageReport.hint", "Tells Kaeso's maintainers which versions are in use, if you agree.")}</Text>
        <KeyValue
          items={[
            ...(r.sending && r.next_at ? [{ label: t("instance.usageReport.next", "Next"), value: when(r.next_at) }] : []),
            { label: t("instance.usageReport.lastSent", "Last sent"), value: when(r.last_sent_at) ?? t("instance.usageReport.never", "Not yet") },
          ]}
        />
        <CodeBlock
          title={t("instance.usageReport.preview", "What Kaeso sends {host} next", { host: reportHost(r) })}
          lang="json"
          code={reportJson(r)}
          collapseAfter={0}
          wrap="phone"
        />
        <span>
          <Link href={docsPage(USAGE_REPORT_DOCS)} external>
            {t("instance.usageReport.docs", "What's sent")}
          </Link>
        </span>
      </div>
    </Sheet>
  );
}

/** The key feedback is signed with, and when it last went out. */
export function FeedbackSheet({ f, open, onOpenChange }: { f: InstanceFeedbackView; open: boolean; onOpenChange: (open: boolean) => void }) {
  return (
    <Sheet open={open} onOpenChange={onOpenChange} title={t("instance.feedback.title", "Feedback from the console")}>
      <div className="flex flex-col gap-24">
        <Text>{t("instance.feedback.hint", "Signed-in people can send Kaeso's maintainers problems and ideas.")}</Text>
        <KeyValue
          items={[
            f.key
              ? { label: t("instance.feedback.key", "Signing key"), value: f.key.fingerprint, mono: true }
              : { label: t("instance.feedback.key", "Signing key"), value: t("instance.feedback.noKey", "Not made yet") },
            {
              label: t("instance.feedback.lastSent", "Last sent"),
              value: f.last_sent_at ? formatDate(f.last_sent_at, { time: true }) : t("instance.feedback.never", "Not yet"),
            },
          ]}
        />
        <Text tone="secondary">{t("instance.feedback.keyHint", "Made at the first feedback; it signs what people send.")}</Text>
        <span>
          <Link href={docsPage(FEEDBACK_DOCS)} external>
            {t("instance.feedback.docs", "What feedback sends")}
          </Link>
        </span>
      </div>
    </Sheet>
  );
}
