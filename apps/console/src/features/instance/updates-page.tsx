import { useState } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import { instanceFeedbackQuery, updateJobsQuery, updatesQuery, usageReportQuery } from "~/api/queries/instance";
import { instanceAnnouncementsQuery } from "~/api/queries/announcements";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { LoadFailed } from "~/features/org/load-failed";
import type { ReleaseToRead } from "~/kaeso/release/release-notes";
import { OnAsk } from "~/kaeso/on-ask";
import { useDesktopInstall } from "~/shell/desktop";
import { lazyReady } from "~/shell/lazy-ready";
import { t } from "~/i18n";
import { InstancePage } from "./instance-page";
import { MaintainersSection } from "./maintainers-section";
import { UpdateHistory, UpdateHistoryLoading } from "./update-history";
import { UpdateSettings, UpdateSettingsLoading } from "./update-settings";
import { onOwnComputer } from "./update-status";
import { UpdateState, UpdateStateLoading } from "./update-state";

const ReleaseNotes = lazyReady(() => import("~/kaeso/release/release-notes").then((m) => m.ReleaseNotes));

export function InstanceUpdatesPage() {
  const [read, setRead] = useState<ReleaseToRead[]>([]);
  const [reading, setReading] = useState(false);
  const onRead = (releases: ReleaseToRead[]) => {
    setRead(releases);
    setReading(true);
  };
  const updates = useQuery({
    ...updatesQuery,
    // Also while nothing runs: an update in the window starts by itself, on a page that may stand open.
    refetchInterval: (q) => (q.state.data?.job?.state === "running" ? 5_000 : 60_000),
  });
  const u = updates.data;
  // All asked for at once, shown from top to bottom: a section waits until the one above has its height, or it would be
  // pushed away just as somebody presses something in it.
  const jobs = useInfiniteQuery(updateJobsQuery);
  const app = useDesktopInstall();
  const report = useQuery(usageReportQuery);
  const feedback = useQuery(instanceFeedbackQuery);
  const announcements = useQuery(instanceAnnouncementsQuery);
  const news = useQuery(whatsNewQuery);
  const running = news.data?.running;
  return (
    <InstancePage title={t("instance.updates.title", "Updates")}>
      {updates.isError && !u ? (
        <LoadFailed query={updates} title={t("instance.updates.failed", "The update status couldn't load")} />
      ) : !u ? (
        <>
          <UpdateStateLoading />
          <UpdateSettingsLoading />
          <UpdateHistoryLoading />
        </>
      ) : (
        <>
          <UpdateState u={u} onRead={onRead} />
          <UpdateSettings u={u} announcements={announcements} />
          {/* Only the updater writes it, so an install on somebody's own computer has one only from a time it had an updater. */}
          {(!onOwnComputer(u, app) || !!jobs.data?.pages[0]?.data.length) && (
            <UpdateHistory jobs={jobs} releases={running ? [...u.releases, running] : u.releases} onRead={(r) => onRead([r])} />
          )}
          {/* Handed down, not asked for again: a second observer mounted on a failed query retries it, which would hide the section again. */}
          {!jobs.isPending && !report.isPending && !feedback.isPending && <MaintainersSection report={report} feedback={feedback} />}
        </>
      )}
      <OnAsk open={reading} onFail={() => setReading(false)}>
        <ReleaseNotes releases={read} open={reading} onClose={() => setReading(false)} />
      </OnAsk>
    </InstancePage>
  );
}
