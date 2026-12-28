import { useMemo, useState, type ReactNode } from "react";
import { useInfiniteQuery, useQuery } from "@tanstack/react-query";
import {
  Badge,
  Banner,
  Button,
  CodeBlock,
  DataTable,
  DialogScope,
  Empty,
  Link,
  Section,
  SettingsGroup,
  SettingsRow,
  Skeleton,
  Status,
  Text,
  Tooltip,
  col,
  icons,
} from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import { Markdown } from "@logicplanes/kaeso-ui/markdown";
import { api, data } from "~/api/client";
import type { ReleaseView, UpdateChannel, UpdateJobView, UpdateMode, UpdateSchedule, UpdatesView, UpdateWeekday } from "~/api/generated/types";
import { instanceFeedbackQuery, updateJobsQuery, updatesQuery, usageReportQuery } from "~/api/queries/instance";
import { useApiMutation } from "~/auth/mutation";
import { httpsHref } from "~/format/links";
import { toast } from "~/shell/toast";
import { PageSection, RowsLoading, SettingsLoading } from "~/shell/settings-page";
import { LoadFailed } from "~/features/org/load-failed";
import { InstancePage } from "./instance-page";
import { UpdateDialog, type Opened } from "./update-dialog";
import { UpdateOutcome, type Retry } from "./update-outcome";
import { UsageReportSettings } from "./usage-report-settings";
import { FeedbackSettings } from "./feedback-settings";
import { checkErrorText, jobResult, REPOSITORY, starsText, UPDATER_DOCS } from "./update-words";
import { installsByItself, manual, manualText, outcomeShown, skipped, updaterInstalls, waitsForAdmin, windowText } from "./update-status";
import { hourLabel, weekdayName } from "~/format/time-zones";
import { t } from "~/i18n";
import { usePhone } from "~/shell/use-phone";
import { showWhatsNew } from "~/shell/whats-new-request";
import { SavedSelect } from "~/kaeso/saved-select";

export function InstanceUpdatesPage() {
  const [opened, setOpened] = useState<Opened | null>(null);
  const [open, setOpen] = useState(false);
  const show = (o: Opened) => {
    setOpened(o);
    setOpen(true);
  };
  const updates = useQuery({
    ...updatesQuery,
    refetchInterval: (q) => (q.state.data?.job?.state === "running" ? 5_000 : false),
  });
  const u = updates.data;
  // All asked for at once, shown from top to bottom: a section waits until the one above has its height, or its loading rows
  // would push it away, or pull it up, just as somebody presses something in it.
  const jobs = useInfiniteQuery(updateJobsQuery);
  const report = useQuery(usageReportQuery);
  useQuery(instanceFeedbackQuery);
  return (
    <InstancePage title={t("instance.updates.title", "Updates")} actions={<StarOnGitHub stars={u?.github_stars} loading={!u && updates.isPending} />}>
      <PageSection title={t("instance.version", "Version")}>
        {updates.isError && !u ? (
          <LoadFailed query={updates} title={t("instance.updates.failed", "The update status couldn't load")} />
        ) : !u ? (
          <RowsLoading rows={[{ control: "field" }]} />
        ) : (
          <UpdateState u={u} onUpdate={(release) => show({ release })} onProgress={(job) => show({ job })} />
        )}
      </PageSection>
      {u ? (
        <>
          <UpdateSettings u={u} />
          {u.latest && <Latest u={u} latest={u.latest} />}
          <History />
          {!jobs.isPending && <UsageReportSettings />}
          {!jobs.isPending && !report.isPending && <FeedbackSettings />}
        </>
      ) : (
        !updates.isError && (
          <SettingsLoading
            sections={[
              {
                title: t("common.settings", "Settings"),
                rows: [
                  {
                    title: t("instance.updates.channel", "Releases"),
                    hint: t("instance.updates.channelHint", "Which releases this install is offered."),
                    control: "field",
                  },
                  {
                    title: t("instance.updates.checks", "Release checks"),
                    hint: t("instance.updates.checksHint", "Kaeso looks for new releases every 5 minutes."),
                    control: "button",
                  },
                  {
                    title: t("instance.updates.mode", "How updates install"),
                    hint: t("instance.updates.automaticHint", "In the update window; major versions wait for you."),
                    control: "field",
                  },
                  {
                    title: t("instance.updates.window", "Update window"),
                    hint: t("instance.updates.windowHint", "When updates install by themselves, in {zone} time.", { zone: "UTC" }),
                    control: "field",
                  },
                ],
              },
            ]}
          />
        )
      )}
      <DialogScope open={open}>{opened && u && <UpdateDialog opened={opened} retry={retryOf(u)} open={open} onOpenChange={setOpen} />}</DialogScope>
    </InstancePage>
  );
}

// There from the first frame, its count's place held while the status loads, so it never moves.
function StarOnGitHub({ stars, loading }: { stars: number | null | undefined; loading: boolean }) {
  const count = starsText(stars);
  return (
    <Button size="sm" variant="ghost" href={REPOSITORY} target="_blank" rel="noopener noreferrer" trailingIcon={icons.externalLink}>
      {t("instance.updates.star", "Star on GitHub")}
      {loading && (
        <>
          {" "}
          <Skeleton shape="word" className="w-24" />
        </>
      )}
      {count && (
        <>
          {" "}
          <Text tone="secondary" tabular>
            {count}
          </Text>
        </>
      )}
    </Button>
  );
}

function updaterText(u: UpdatesView): string | null {
  switch (u.updater.state) {
    case "not_installed":
      return t("instance.updates.noUpdater", "The updater is off; run the installer with --updater to turn it on.");
    case "unreachable":
      return t("instance.updates.updaterDown", "The updater doesn't answer; check that its container runs.");
    case "outdated":
      return u.latest ? t("instance.updates.updaterOld", "This release needs a newer updater; update once with the installer.") : null;
    default:
      return null;
  }
}

function stateText(u: UpdatesView): ReactNode {
  const latest = u.latest;
  if (u.installed_with === "helm") return t("instance.updates.helmInstall", "This install runs on Kubernetes; update it with Helm.");
  if (latest && u.manual)
    switch (u.manual) {
      case "major":
        return t("instance.updates.waitsMajor", "Kaeso {version} is a new major version; it waits for you.", { version: latest.version });
      case "manual_steps":
        return t("instance.updates.waitsSteps", "Kaeso {version} needs steps by hand; it waits for you.", { version: latest.version });
      default:
        return t("instance.updates.waitsUnprepared", "The updater can't install Kaeso {version}; it waits for you.", { version: latest.version });
    }
  const updater = updaterText(u);
  if (updater) return updater;
  if (latest && skipped(u) && installsByItself(u))
    return t("instance.updates.skipped", "Kaeso {version} failed, so the update window skips it.", { version: latest.version });
  if (u.check.error)
    return (
      <Tooltip content={checkErrorText(u.check.error)}>
        <span>{t("instance.updates.checkFailed", "The last release check failed; Kaeso tries again shortly.")}</span>
      </Tooltip>
    );
  if (!u.settings.check) return t("instance.updates.checkOffHint", "Checking is off in the gateway's configuration.");
  return manual(u) ? manualText(u) : windowText(u);
}

function retryOf(u: UpdatesView): Retry {
  if (installsByItself(u)) return "window";
  return manual(u) && updaterInstalls(u) ? "update-now" : null;
}

function UpdateState({ u, onUpdate, onProgress }: { u: UpdatesView; onUpdate: (release: ReleaseView) => void; onProgress: (job: string) => void }) {
  const running = u.job?.state === "running" ? u.job : null;
  const latest = u.latest;
  const status = running ? (
    <>
      <Status tone="info">{t("instance.updates.updating", "Updating")}</Status>
      <Button size="sm" onClick={() => onProgress(running.id)}>
        {t("instance.updates.showProgress", "Show progress")}
      </Button>
    </>
  ) : latest && waitsForAdmin(u) ? (
    <Badge tone={manual(u) && u.can_apply && !skipped(u) ? "info" : "warning"}>
      {t("instance.updates.availableVersion", "{version} available", { version: latest.version })}
    </Badge>
  ) : latest ? (
    <Badge tone="info">{t("instance.updates.installsNext", "{version} installs next", { version: latest.version })}</Badge>
  ) : u.state === "up_to_date" ? (
    <Status tone="success" icon={icons.success}>
      {t("instance.updates.upToDate", "Up to date")}
    </Status>
  ) : undefined;
  const description = running ? t("instance.updates.runningTitle", "Updating to Kaeso {version}", { version: running.to }) : stateText(u);
  const job = u.job;
  return (
    <>
      <SettingsGroup>
        <SettingsRow
          title={t("instance.updates.runningVersion", "Kaeso {version}", { version: u.current })}
          description={description}
          control={
            <div className="flex min-w-0 flex-wrap items-center gap-8">
              <Button size="sm" variant="ghost" onClick={showWhatsNew}>
                {t("instance.updates.whatsNew", "What's new")}
              </Button>
              {status}
              {!running && latest && u.can_apply && (
                <Button size="sm" variant={manual(u) ? "primary" : "secondary"} leadingIcon={icons.update} onClick={() => onUpdate(latest)}>
                  {t("instance.updates.updateNow", "Update now")}
                </Button>
              )}
            </div>
          }
        />
      </SettingsGroup>
      {job && outcomeShown(u, job) && <UpdateOutcome job={job} retry={retryOf(u)} className="mt-16" />}
    </>
  );
}

function manualReason(u: UpdatesView, version: string): string {
  if (u.installed_with === "helm")
    return u.manual === "major"
      ? t("instance.updates.helmMajor", "Kaeso {version} is a new major version: read the upgrade guide, then update with Helm.", { version })
      : t("instance.updates.helmSteps", "A release on the way asks for steps of its own: follow the upgrade guide, then update with Helm.");
  switch (u.manual) {
    case "major":
      return t("instance.updates.manualMajor", "Kaeso {version} is a new major version: read the upgrade guide, then update with the installer.", { version });
    case "manual_steps":
      return t("instance.updates.manualSteps", "A release on the way asks for steps of its own: follow the upgrade guide, then update with the installer.");
    default:
      return t("instance.updates.manualUnprepared", "The updater can't install this release: update with the installer.");
  }
}

const INSTALLER = "curl -fsSL https://kaeso.app/install.sh | sh";
const TURN_ON_UPDATER = `${INSTALLER} -s -- --updater`;
const START_UPDATER = "docker compose up -d --wait";
const HELM_CHART = "oci://ghcr.io/logicplanes/charts/kaeso";

function Latest({ u, latest }: { u: UpdatesView; latest: ReleaseView }) {
  const helm = u.installed_with === "helm";
  // The release's name and namespace are the operator's; the docs install it as `kaeso` in `kaeso`.
  const update = helm
    ? `helm upgrade kaeso ${HELM_CHART} --namespace kaeso --version ${latest.version} --reset-then-reuse-values`
    : `${INSTALLER} -s -- --update --version ${latest.version}`;
  const helmTitle = t("instance.updates.helmTitle", "Update with Helm, with your release's name and namespace");
  const guide = httpsHref(u.upgrade_guide);
  const only = u.releases.length === 1 && u.releases[0]?.version === latest.version;
  const onlyUrl = only ? httpsHref(latest.url) : undefined;
  return (
    <Section
      spacing="settings"
      title={t("instance.updates.release", "Kaeso {version}", { version: latest.version })}
      description={t("instance.updates.published", "Published {date}", { date: formatDate(latest.published_at) })}
      actions={
        onlyUrl && (
          <Link href={onlyUrl} external variant="quiet">
            {t("instance.updates.onGitHub", "On GitHub")}
          </Link>
        )
      }
    >
      <div className="flex flex-col gap-16">
        {u.manual ? (
          <>
            <Banner
              tone="warning"
              title={helm ? t("instance.updates.withHelm", "Update with Helm") : t("instance.updates.withInstaller", "Update with the installer")}
              actions={
                guide && (
                  <Button size="sm" href={guide} target="_blank" rel="noopener noreferrer" trailingIcon={icons.externalLink}>
                    {t("instance.updates.guide", "Open the upgrade guide")}
                  </Button>
                )
              }
            >
              {manualReason(u, latest.version)}
            </Banner>
            <CodeBlock
              title={helm ? helmTitle : t("instance.updates.thenUpdateTitle", "Then update, in the install's folder")}
              lang="bash"
              code={update}
              collapseAfter={0}
            />
          </>
        ) : helm ? (
          <CodeBlock title={helmTitle} lang="bash" code={update} collapseAfter={0} />
        ) : u.updater.state === "not_installed" ? (
          <div className="flex flex-col gap-12">
            <CodeBlock
              title={t("instance.updates.turnOnTitle", "Turn the updater on, in the install's folder")}
              lang="bash"
              code={TURN_ON_UPDATER}
              collapseAfter={0}
            />
            <Link href={UPDATER_DOCS} external>
              {t("instance.updates.aboutUpdater", "How the updater works")}
            </Link>
          </div>
        ) : u.updater.state === "unreachable" ? (
          <CodeBlock
            title={t("instance.updates.startUpdaterTitle", "Start the updater again, in the install's folder")}
            lang="bash"
            code={START_UPDATER}
            collapseAfter={0}
          />
        ) : (
          (u.updater.state === "outdated" || skipped(u) || !updaterInstalls(u)) && (
            <CodeBlock
              title={t("instance.updates.updateOnceTitle", "Update once with the installer, in the install's folder")}
              lang="bash"
              code={update}
              collapseAfter={0}
            />
          )
        )}
        {u.releases.map((r) => (
          <Notes key={r.version} release={r} named={!only} />
        ))}
      </div>
    </Section>
  );
}

// With one release, the section's title and description already name it and its day; its notes only add what they don't.
function Notes({ release, named }: { release: ReleaseView; named: boolean }) {
  const url = httpsHref(release.url);
  const badges = (
    <>
      {release.prerelease && <Badge>{t("instance.updates.prerelease", "Pre-release")}</Badge>}
      {release.major && <Badge tone="warning">{t("instance.updates.major", "Major version")}</Badge>}
    </>
  );
  return (
    <section aria-label={t("instance.updates.notesOf", "Release notes of {version}", { version: release.version })} className="mt-8 flex flex-col gap-8">
      <div className="flex flex-col gap-8">
        {named ? (
          <span className="flex flex-wrap items-center gap-8">
            <Text weight="medium">{release.version}</Text>
            {badges}
            <Text variant="small" tone="secondary">
              {formatDate(release.published_at)}
            </Text>
            {url && (
              <Link href={url} external variant="quiet" className="ml-auto">
                {t("instance.updates.onGitHub", "On GitHub")}
              </Link>
            )}
          </span>
        ) : (
          (release.prerelease || release.major) && <span className="flex flex-wrap items-center gap-8">{badges}</span>
        )}
        {release.notes.trim() ? (
          <Markdown text={release.notes} headingLevel={4} size="small" collapseAfter={2400} />
        ) : (
          <Text variant="small" tone="secondary">
            {t("instance.updates.noNotes", "This release has no notes.")}
          </Text>
        )}
      </div>
    </section>
  );
}

type SettingsChange = {
  channel?: UpdateChannel;
  mode?: UpdateMode;
  schedule?: UpdateSchedule;
};

function savedText(body: SettingsChange): string {
  if (body.mode !== undefined)
    return body.mode === "automatic"
      ? t("instance.updates.autoOn", "Updates now install automatically")
      : t("instance.updates.autoOff", "You now install each update yourself");
  if (body.schedule) return t("instance.updates.scheduleSaved", "Update window saved");
  return t("instance.updates.channelSaved", "Channel saved");
}

const WEEKDAYS: UpdateWeekday[] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];
const HOURS = Array.from({ length: 24 }, (_, h) => h);

function UpdateSettings({ u }: { u: UpdatesView }) {
  const save = useApiMutation({
    mutationFn: async (body: SettingsChange) => data(await api.PATCH("/platform/v1/instance/updates/settings", { body })),
    invalidates: [["instance", "updates"]],
    onSuccess: (_, body) => toast.success(savedText(body)),
  });
  const s = u.settings;
  const schedule = s.schedule;
  const check = useApiMutation({
    mutationFn: async () => data(await api.POST("/platform/v1/instance/updates/check")),
    invalidates: [["instance", "updates"]],
    onSuccess: (after) => {
      if (after.check.error) toast.error(t("instance.updates.checkFailed", "The last release check failed; Kaeso tries again shortly."));
      else if (after.latest) toast.success(t("instance.updates.found", "Kaeso {version} is out", { version: after.latest.version }));
      else toast.success(t("instance.updates.noneNewer", "Kaeso is up to date"));
    },
  });

  const plan = (change: Partial<UpdateSchedule>) =>
    save.mutateAsync({ schedule: { frequency: schedule.frequency, weekday: schedule.weekday, hour: schedule.hour, ...change } });
  return (
    <Section spacing="settings" title={t("common.settings", "Settings")}>
      <SettingsGroup>
        <SettingsRow
          title={t("instance.updates.channel", "Releases")}
          description={t("instance.updates.channelHint", "Which releases this install is offered.")}
          control={
            <SavedSelect
              aria-label={t("instance.updates.channel", "Releases")}
              size="sm"
              fullWidth
              value={s.channel}
              waits={save.isPending}
              save={(channel) => save.mutateAsync({ channel: channel === "prerelease" ? "prerelease" : "stable" })}
              options={[
                {
                  value: "stable",
                  label: t("instance.updates.stable", "Stable releases"),
                  description: t("instance.updates.stableHint", "Tested releases; the right choice for almost every install."),
                },
                {
                  value: "prerelease",
                  label: t("instance.updates.withPre", "Stable and pre-releases"),
                  description: t("instance.updates.withPreHint", "Also release candidates, a few days before each release."),
                },
              ]}
            />
          }
        />
        <SettingsRow
          title={t("instance.updates.checks", "Release checks")}
          description={
            s.check
              ? t("instance.updates.checksHint", "Kaeso looks for new releases every 5 minutes.")
              : t("instance.updates.checksOffHint", "Off in the configuration; Check now still looks once.")
          }
          control={
            <Button size="sm" loading={check.isPending} onClick={() => check.mutate()}>
              {t("instance.updates.checkNow", "Check now")}
            </Button>
          }
        />
        {u.installed_with !== "helm" && (
          <SettingsRow
            title={t("instance.updates.mode", "How updates install")}
            description={
              s.mode === "automatic"
                ? t("instance.updates.automaticHint", "In the update window; major versions wait for you.")
                : t("instance.updates.manualHint", "You start each update on this page once one is out.")
            }
            control={
              <SavedSelect
                aria-label={t("instance.updates.mode", "How updates install")}
                size="sm"
                fullWidth
                value={s.mode}
                waits={save.isPending}
                save={(mode) => save.mutateAsync({ mode: mode === "automatic" ? "automatic" : "manual" })}
                options={[
                  {
                    value: "automatic",
                    label: t("instance.updates.automatic", "Automatically"),
                    description: t("instance.updates.automaticOption", "Kaeso installs new releases in the update window."),
                    disabled: s.mode !== "automatic" && u.updater.state === "not_installed",
                  },
                  {
                    value: "manual",
                    label: t("instance.updates.manual", "Manually"),
                    description: t("instance.updates.manualOption", "Nothing installs until an admin presses Update now."),
                  },
                ]}
              />
            }
          />
        )}
        {u.installed_with !== "helm" && s.mode === "automatic" && (
          <SettingsRow
            title={t("instance.updates.window", "Update window")}
            description={t("instance.updates.windowHint", "When updates install by themselves, in {zone} time.", { zone: schedule.timezone })}
            control={
              <div className="flex flex-wrap items-center gap-8 *:grow sm:min-w-240">
                <div className="w-120">
                  <SavedSelect
                    aria-label={t("instance.updates.frequency", "How often")}
                    size="sm"
                    fullWidth
                    value={schedule.frequency}
                    waits={save.isPending}
                    save={(f) => plan({ frequency: f === "weekly" ? "weekly" : "daily" })}
                    options={[
                      { value: "daily", label: t("instance.updates.daily", "Daily") },
                      { value: "weekly", label: t("instance.updates.weekly", "Weekly") },
                    ]}
                  />
                </div>
                {schedule.frequency === "weekly" && (
                  <div className="w-140">
                    <SavedSelect
                      aria-label={t("instance.updates.day", "Day")}
                      size="sm"
                      fullWidth
                      value={schedule.weekday}
                      waits={save.isPending}
                      save={(d) => plan({ weekday: d as UpdateWeekday })}
                      options={WEEKDAYS.map((value, i) => ({ value, label: weekdayName(i) }))}
                    />
                  </div>
                )}
                <div className="w-96">
                  <SavedSelect
                    aria-label={t("instance.updates.time", "Time")}
                    size="sm"
                    fullWidth
                    value={String(schedule.hour)}
                    waits={save.isPending}
                    save={(h) => plan({ hour: Number(h) })}
                    options={HOURS.map((h) => ({ value: String(h), label: hourLabel(h) }))}
                  />
                </div>
              </div>
            }
          />
        )}
      </SettingsGroup>
    </Section>
  );
}

function History() {
  const jobs = useInfiniteQuery(updateJobsQuery);
  const rows = useMemo(() => jobs.data?.pages.flatMap((p) => p.data) ?? [], [jobs.data]);
  const phone = usePhone();
  const startedBy = (j: UpdateJobView) =>
    j.automatic ? t("instance.updates.automatically", "Automatically") : (j.started_by?.name ?? t("instance.updates.deletedUser", "Deleted user"));
  // Sized for the longest of en, de and zh-CN with padding ("2026年11月24日 01:05", "Gelöschter Benutzer"); 648px in all,
  // so Started by still fits beside the others in the settings column.
  const all = [
    col.custom(
      { id: "when", header: t("instance.updates.when", "When"), size: 192, priority: 1 },
      (j: UpdateJobView) => j.started_at,
      (at: string) => <Text tabular>{formatDate(at, { time: true })}</Text>,
    ),
    col.custom(
      { id: "versions", header: t("instance.updates.versions", "Versions"), size: 136, priority: 1, grow: true },
      (j: UpdateJobView) => j,
      (j: UpdateJobView) => {
        const versions = t("instance.updates.fromTo", "{from} to {to}", { from: j.from, to: j.to });
        if (!phone) return <Text truncate>{versions}</Text>;
        return (
          <span className="flex min-w-0 flex-col gap-2">
            <Text weight="medium" truncate>
              {versions}
            </Text>
            <Text variant="small" tone="secondary" tabular truncate>
              {formatDate(j.started_at, { time: true })} · {startedBy(j)}
            </Text>
          </span>
        );
      },
    ),
    col.custom(
      { id: "result", header: t("instance.updates.result", "Result"), size: 152, priority: 1 },
      (j: UpdateJobView) => j,
      (j: UpdateJobView) => {
        const r = jobResult(j);
        return (
          <Status tone={r.tone} hint={r.detail}>
            {r.label}
          </Status>
        );
      },
    ),
    col.custom({ id: "by", header: t("instance.updates.by", "Started by"), size: 168, priority: 2 }, startedBy, (name: string) => <Text truncate>{name}</Text>),
  ].map((c) => ({ ...c, enableSorting: false }));
  // A phone's row says when and by whom under the versions, the result stands at its end.
  const columns = phone ? all.filter((c) => c.id === "versions" || c.id === "result") : all;
  return (
    <Section
      spacing="settings"
      title={t("instance.updates.history", "History")}
      description={t("instance.updates.historyHint", "Every update is also in the instance audit log.")}
    >
      <DataTable
        aria-label={t("instance.updates.history", "History")}
        data={rows}
        columns={columns}
        listOnPhone
        getRowId={(r) => r.id}
        density="comfortable"
        loading={jobs.isPending}
        error={jobs.isError && rows.length === 0 ? t("instance.updates.historyFailed", "The update history couldn't load") : undefined}
        onRetry={() => void jobs.refetch()}
        hasMore={jobs.hasNextPage}
        loadingMore={jobs.isFetchingNextPage}
        onLoadMore={() => void jobs.fetchNextPage()}
        empty={
          <Empty
            size="compact"
            title={t("instance.updates.noHistory", "No updates yet")}
            description={t("instance.updates.noHistoryHint", "Each update the updater installs shows up here, with how it ended.")}
          />
        }
      />
    </Section>
  );
}
