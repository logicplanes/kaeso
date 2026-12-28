import { useEffect, useMemo, useRef } from "react";
import type { UseInfiniteQueryResult } from "@tanstack/react-query";
import { Button, Empty, Section, SettingsGroup, SettingsRow, Skeleton, Status, Text } from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import type { UpdateJobView } from "~/api/generated/types";
import { LoadFailed } from "~/features/org/load-failed";
import { firstSentence } from "~/kaeso/release/brief";
import type { ReleaseToRead } from "~/kaeso/release/release-notes";
import { t } from "~/i18n";
import { dayText } from "./update-when";
import { jobResult, REPOSITORY } from "./update-words";

interface Jobs {
  pages: { data: UpdateJobView[] }[];
}

// Goes on after a colon: English begins small there, German keeps its capital.
const inSentence = (text: string) => text.replace(/[.。]$/, "").replace(/^(The|This|Your) /, (first) => first.toLowerCase());

function Row({ job: j, readable, onRead }: { job: UpdateJobView; readable: ReleaseToRead | undefined; onRead: (r: ReleaseToRead) => void }) {
  const result = jobResult(j);
  const by = j.automatic ? t("instance.updates.automatically", "Automatically") : (j.started_by?.name ?? t("instance.updates.deletedUser", "Deleted user"));
  const wrong = j.state !== "running" && (j.state !== "succeeded" || !!result.detail);
  return (
    <SettingsRow
      title={
        <span className="flex flex-wrap items-center gap-x-12 gap-y-2">
          <Text weight="medium" tabular className="min-w-56">
            {j.to}
          </Text>
          {wrong ? (
            <Status tone={result.tone} wrap className="min-w-0 max-sm:w-full sm:flex-1">
              {result.detail
                ? t("instance.updates.endedWhy", "{result}: {why}", { result: result.label, why: inSentence(firstSentence(result.detail)) })
                : result.label}
            </Status>
          ) : (
            <Text tone="secondary" weight="regular">
              {j.state === "running" ? result.label : by}
            </Text>
          )}
        </span>
      }
      value={
        <time dateTime={j.started_at} title={formatDate(j.started_at, { time: true })}>
          {dayText(j.started_at)}
        </time>
      }
      {...(readable ? { onClick: () => onRead(readable) } : { href: `${REPOSITORY}/releases/tag/v${j.to}` })}
    />
  );
}

function RowsWaiting() {
  return (
    <SettingsGroup plain>
      {[0, 1, 2].map((i) => (
        <SettingsRow
          key={i}
          title={<Skeleton shape="word" className="w-180" {...(i === 0 ? { announce: true } : {})} />}
          value={<Skeleton shape="word" className="w-96" />}
        />
      ))}
    </SettingsGroup>
  );
}

/** The first rows of the history, while the page above it loads. */
export function UpdateHistoryLoading() {
  return (
    <Section spacing="settings" title={t("instance.updates.history", "Updates so far")}>
      <RowsWaiting />
    </Section>
  );
}

/** Every update the updater ran, newest first, each leading to what its release brought. */
export function UpdateHistory({
  jobs,
  releases,
  onRead,
}: {
  jobs: UseInfiniteQueryResult<Jobs>;
  releases: ReleaseToRead[];
  onRead: (r: ReleaseToRead) => void;
}) {
  const rows = useMemo(() => jobs.data?.pages.flatMap((p) => p.data) ?? [], [jobs.data]);
  // The older ones push Load more away, so who pressed it goes on at the first of them.
  const list = useRef<HTMLDivElement>(null);
  const asked = useRef<number>(undefined);
  useEffect(() => {
    if (asked.current === undefined || rows.length <= asked.current) return;
    list.current?.children[asked.current]?.querySelector<HTMLElement>("a, button")?.focus();
    asked.current = undefined;
  }, [rows]);
  return (
    <Section spacing="settings" title={t("instance.updates.history", "Updates so far")}>
      {jobs.isPending ? (
        <RowsWaiting />
      ) : jobs.isError && rows.length === 0 ? (
        <LoadFailed query={jobs} title={t("instance.updates.historyFailed", "The update history couldn't load")} />
      ) : rows.length === 0 ? (
        <Empty
          size="compact"
          title={t("instance.updates.noHistory", "No updates yet")}
          description={t("instance.updates.noHistoryHint", "Each update the updater installs shows up here, with how it ended.")}
        />
      ) : (
        <>
          <SettingsGroup plain ref={list} aria-label={t("instance.updates.history", "Updates so far")}>
            {rows.map((j) => (
              <Row key={j.id} job={j} readable={releases.find((r) => r.version === j.to)} onRead={onRead} />
            ))}
          </SettingsGroup>
          {jobs.hasNextPage && (
            <Button
              size="sm"
              className="mt-12"
              loading={jobs.isFetchingNextPage}
              onClick={() => {
                asked.current = rows.length;
                void jobs.fetchNextPage();
              }}
            >
              {t("instance.updates.older", "Load more")}
            </Button>
          )}
        </>
      )}
    </Section>
  );
}
