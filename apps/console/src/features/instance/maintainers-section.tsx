import { useState } from "react";
import type { UseQueryResult } from "@tanstack/react-query";
import { Section, SettingsGroup, SettingsRow, Status, TextAction } from "@logicplanes/kaeso-ui";
import type { InstanceFeedbackView, UsageReportView } from "~/api/generated/types";
import { LoadFailed } from "~/features/org/load-failed";
import { OnAsk } from "~/kaeso/on-ask";
import { lazyReady } from "~/shell/lazy-ready";
import { t } from "~/i18n";
import { FeedbackSwitch, feedbackText } from "./feedback-settings";
import { UsageReportSwitch, reportText } from "./usage-report-settings";

const UsageReportSheet = lazyReady(() => import("./maintainers-sheets").then((m) => m.UsageReportSheet));
const FeedbackSheet = lazyReady(() => import("./maintainers-sheets").then((m) => m.FeedbackSheet));

/** On a phone on a line of its own: behind the sentence it stood there or not by a pixel, and moved once the font arrived. */
const Details = ({ onClick, children }: { onClick: () => void; children: string }) => (
  <span className="max-sm:block">
    <TextAction onClick={onClick}>{children}</TextAction>
  </span>
);

function Report({ query }: { query: UseQueryResult<UsageReportView> }) {
  const [open, setOpen] = useState(false);
  const r = query.data;
  if (!r) return <LoadFailed size="compact" query={query} title={t("instance.usageReport.failed", "The usage report couldn't load")} />;
  return (
    <>
      <SettingsRow
        title={t("instance.usageReport.title", "Anonymous usage report")}
        description={
          <>
            {r.last_error ? (
              <Status tone="warning" size="sm" wrap>
                {t("instance.usageReport.lastFailed", "The last report wasn't taken: {error}", { error: r.last_error })}
              </Status>
            ) : (
              reportText(r)
            )}{" "}
            <Details onClick={() => setOpen(true)}>{t("instance.usageReport.see", "See what it says")}</Details>
          </>
        }
        control={<UsageReportSwitch r={r} />}
      />
      <OnAsk open={open} onFail={() => setOpen(false)}>
        <UsageReportSheet r={r} open={open} onOpenChange={setOpen} />
      </OnAsk>
    </>
  );
}

function Feedback({ query }: { query: UseQueryResult<InstanceFeedbackView> }) {
  const [open, setOpen] = useState(false);
  const f = query.data;
  if (!f) return <LoadFailed size="compact" query={query} title={t("instance.feedback.failed", "The feedback settings couldn't load")} />;
  return (
    <>
      <SettingsRow
        title={t("instance.feedback.title", "Feedback from the console")}
        description={
          <>
            {feedbackText(f)} <Details onClick={() => setOpen(true)}>{t("instance.feedback.see", "See how it's sent")}</Details>
          </>
        }
        control={<FeedbackSwitch f={f} />}
      />
      <OnAsk open={open} onFail={() => setOpen(false)}>
        <FeedbackSheet f={f} open={open} onOpenChange={setOpen} />
      </OnAsk>
    </>
  );
}

/** What the install tells Kaeso's maintainers, each with its switch in sight. */
export function MaintainersSection({ report, feedback }: { report: UseQueryResult<UsageReportView>; feedback: UseQueryResult<InstanceFeedbackView> }) {
  return (
    <Section spacing="settings" title={t("instance.maintainers", "For Kaeso's maintainers")}>
      <SettingsGroup>
        <Report query={report} />
        <Feedback query={feedback} />
      </SettingsGroup>
    </Section>
  );
}
