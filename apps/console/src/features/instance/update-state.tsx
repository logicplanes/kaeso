import { useEffect, useState, type ReactNode } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Badge, Button, CodeBlock, Link, Section, SettingsPanel, Skeleton, Status, Text, TextAction, VersionHead, icons } from "@logicplanes/kaeso-ui";
import type { ReleaseView, UpdateJobView, UpdatesView } from "~/api/generated/types";
import { updateJobQuery } from "~/api/queries/instance";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { CheckLine, CheckNow, Dot } from "~/kaeso/release/check-line";
import { ReleaseBrief } from "~/kaeso/release/release-brief";
import type { ReleaseToRead } from "~/kaeso/release/release-notes";
import { OnAsk } from "~/kaeso/on-ask";
import { lazyReady } from "~/shell/lazy-ready";
import { t } from "~/i18n";
import { updateInstall, useDesktopInstall, type DesktopInstall } from "~/shell/desktop";
import { PageHead } from "~/shell/settings-page";
import { listOf } from "~/format/list";
import { manual, onOwnComputer, outcomeShown } from "./update-status";
import { nextText, outSince, updatingSince, whenChecked } from "./update-when";
import { checkErrorText, jobResult } from "./update-words";
import { endedText, OutcomeLine, UpdateOutcome, UpdaterSaid } from "./update-outcome";
import { UpdateSteps } from "./update-steps";
import { wayToUpdate, type Way } from "./update-ways";

const UpdateDialog = lazyReady(() => import("./update-dialog").then((m) => m.UpdateDialog));

export type Read = (releases: ReleaseToRead[]) => void;

// The update this page follows: the one that runs, or the one Update now started, until the page is left. While Kaeso
// switches over nothing answers, so the last answer stays on the page and the next one is asked for until it comes.
function useFollowed(u: UpdatesView) {
  const queryClient = useQueryClient();
  const running = u.job?.state === "running" ? u.job : null;
  const latest = u.latest ?? null;
  const [followed, setFollowed] = useState<{ id: string; release: ReleaseView | null } | null>(running && { id: running.id, release: latest });
  if (running && running.id !== followed?.id) setFollowed({ id: running.id, release: latest });
  const query = useQuery({
    ...updateJobQuery(followed?.id ?? ""),
    enabled: followed !== null,
    retry: true,
    retryDelay: 2_000,
    refetchInterval: (q) => (q.state.data && q.state.data.state !== "running" ? false : 2_000),
  });
  const job = followed && (query.data ?? (running?.id === followed.id ? running : undefined));
  const ended = !!job && job.state !== "running";
  useEffect(() => {
    if (ended) void queryClient.invalidateQueries({ queryKey: ["instance", "updates"] });
  }, [ended, queryClient]);
  return {
    job: job ?? null,
    release: followed?.release ?? null,
    away: query.isError || query.failureCount > 0,
    follow: (started: UpdateJobView) => {
      queryClient.setQueryData(updateJobQuery(started.id).queryKey, started);
      setFollowed({ id: started.id, release: latest });
    },
  };
}

// From a release that is out to its steps to its end the panel may grow once, for the steps, and never gets lower.
function Card({ state, foot, children }: { state: keyof typeof CARD; foot: ReactNode; children: ReactNode }) {
  return (
    <Section spacing="settings" title={CARD[state]()}>
      <SettingsPanel state={state} foot={foot} aria-label={t("instance.version", "Version")}>
        {children}
      </SettingsPanel>
    </Section>
  );
}

const CARD = {
  running: () => t("instance.updates.cardRunning", "Updating"),
  done: () => t("instance.updates.cardDone", "Just updated"),
  failed: () => t("instance.updates.cardFailed", "Last update"),
  out: () => t("instance.updates.cardOut", "New version"),
};

interface HeadProps {
  version: string;
  from?: string;
  action?: ReactNode;
  place?: "panel" | "page";
  children: ReactNode;
}

function Head({ version, from, action, place = "panel", children }: HeadProps) {
  return (
    <VersionHead
      version={version}
      place={place}
      actions={action}
      {...(from ? { from, label: t("instance.updates.fromTo", "{from} to {to}", { from, to: version }) } : {})}
    >
      {children}
    </VersionHead>
  );
}

function WayBlock({ way }: { way: Way }) {
  return (
    <>
      {way.title && (
        <div className="flex flex-col gap-4">
          <Text weight="medium">{way.title}</Text>
          <Text tone="secondary" className="text-pretty">
            {way.why}
          </Text>
        </div>
      )}
      {way.command && <CodeBlock title={way.command.title} lang="bash" code={way.command.code} collapseAfter={0} wrap />}
      {way.docs && (
        <span>
          <Link variant="action" href={way.docs.href} external>
            {way.docs.label}
          </Link>
        </span>
      )}
    </>
  );
}

const Notes = ({ onClick }: { onClick: () => void }) => (
  <span>
    <Button size="sm" onClick={onClick}>
      {t("instance.updates.releaseNotes", "Release notes")}
    </Button>
  </span>
);

const Guide = ({ href, primary = false }: { href: string; primary?: boolean }) => (
  <Button variant={primary ? "primary" : "secondary"} href={href} target="_blank" rel="noopener noreferrer" trailingIcon={icons.externalLink}>
    {t("instance.updates.guide", "Upgrade guide")}
  </Button>
);

/** The head of a page that is up to date, while its status loads. */
export function UpdateStateLoading() {
  return (
    <PageHead>
      <VersionHead place="page" version={<Skeleton announce shape="word" className="w-120" />} actions={<Skeleton shape="field" className="w-120" />}>
        <span>
          <Skeleton shape="word" className="w-240" />
        </span>
      </VersionHead>
    </PageHead>
  );
}

export function UpdateState({ u, onRead }: { u: UpdatesView; onRead: Read }) {
  const { job, release, away, follow } = useFollowed(u);
  const [asking, setAsking] = useState(false);
  const app = useDesktopInstall();
  const latest = u.latest;
  const running = job?.state === "running" ? job : null;
  const ended = job && !running ? job : u.job;
  const done = job?.state === "succeeded" && !job.reason ? job : null;
  const past = !running && !done && ended && outcomeShown(u, ended) ? ended : null;
  // A release after the one that went wrong takes the panel; the history keeps how that one ended. What somebody still has
  // to see to is said beside the new one.
  const newer = !!past && !!latest && latest.version !== past.to;
  const failed = newer ? null : past;
  const open = newer && past.state !== "failed" && past.state !== "rolled_back" ? past : null;
  const way = latest && wayToUpdate(u, latest, app);
  const byApp = !!app && !latest?.prerelease && onOwnComputer(u, app);
  const check = <CheckLine small u={u} />;
  const silent = u.updater.state === "unreachable" && u.installed_with !== "helm" && !u.manual && (
    <Status tone="warning">{t("instance.updates.updaterSilent", "The updater doesn't answer")}</Status>
  );

  const updateNow = (primary: boolean, label: string, icon = icons.update) =>
    latest &&
    (byApp || u.can_apply) && (
      <Button variant={primary ? "primary" : "secondary"} leadingIcon={icon} onClick={() => (byApp ? updateInstall() : setAsking(true))}>
        {label}
      </Button>
    );

  const card = () => {
    if (running)
      return (
        <Card
          state="running"
          foot={
            <Text variant="small" tone="secondary">
              {away
                ? t("instance.updates.awayPage", "Kaeso is switching over; this page comes back by itself.")
                : t("instance.updates.leavePage", "You can leave this page; the update goes on without it.")}
            </Text>
          }
        >
          <Head version={running.to} from={running.from}>
            <span>{updatingSince(running.started_at)}</span>
          </Head>
          <UpdateSteps job={running} />
        </Card>
      );
    if (done)
      return (
        <Card state="done" foot={check}>
          <Head
            version={done.to}
            action={
              <Button variant="primary" onClick={() => window.location.reload()}>
                {t("instance.updates.reload", "Reload the console")}
              </Button>
            }
          >
            <Status tone="success" icon={icons.success}>
              {t("instance.updates.updatedFrom", "Updated just now from {version}", { version: done.from })}
            </Status>
          </Head>
          {release && <ReleaseBrief notes={release.notes} />}
        </Card>
      );
    if (failed) {
      const guide = failed.state === "rollback_failed" || failed.state === "needs_attention" ? u.upgrade_guide : undefined;
      const again = updateNow(failed.state === "failed", t("common.tryAgain", "Try again"), icons.retry);
      return (
        <Card
          state="failed"
          foot={
            <>
              <span>{latest ? nextText(u, latest, failed.state === "failed", app) : guide ? t("instance.updates.nextSteps", "Waits for you") : ""}</span>
              {check}
            </>
          }
        >
          <Head version={failed.to} {...(failed.state === "succeeded" ? {} : { from: failed.from })} action={guide ? <Guide primary href={guide} /> : again}>
            <OutcomeLine job={failed} current={u.current} />
          </Head>
          <UpdateOutcome job={failed} u={u} />
          {silent}
          {way && (failed.state === "rolled_back" || !u.can_apply) && <WayBlock way={way} />}
          {failed.detail && <UpdaterSaid detail={failed.detail} />}
        </Card>
      );
    }
    if (latest) {
      const now = updateNow(byApp ? !app.automatic : manual(u), t("instance.updates.updateNow", "Update now"));
      const others = u.releases.filter((r) => r.version !== latest.version).map((r) => r.version);
      return (
        <Card
          state="out"
          foot={
            <>
              <span>{nextText(u, latest, false, app)}</span>
              {check}
            </>
          }
        >
          <Head
            version={latest.version}
            from={u.current}
            action={
              way?.guide && byApp ? (
                <>
                  <Guide href={way.guide} />
                  {now}
                </>
              ) : way?.guide ? (
                <Guide href={way.guide} />
              ) : (
                now
              )
            }
          >
            {silent && (
              <>
                {silent}
                <Dot />
              </>
            )}
            <span>{outSince(latest.published_at)}</span>
            {latest.prerelease && <Badge>{t("instance.updates.prerelease", "Pre-release")}</Badge>}
          </Head>
          {open && (
            <Status tone={jobResult(open).tone} wrap>
              {t("instance.updates.stillOpen", "{version}: {ended}", { version: open.to, ended: endedText(open) })}
            </Status>
          )}
          {others.length > 0 && (
            <Text tone="secondary">
              {t("instance.updates.alsoBrings", "Brings {versions} with it.", { versions: listOf(others.reverse()) })}{" "}
              <TextAction onClick={() => onRead(u.releases)}>{t("instance.updates.allReleases", "All {count}", { count: u.releases.length })}</TextAction>
            </Text>
          )}
          {way && <WayBlock way={way} />}
          {u.manual !== "major" && <ReleaseBrief notes={latest.notes} leadOnly={!!way && u.installed_with !== "helm" && u.updater.state !== "not_installed"} />}
          <Notes onClick={() => onRead([latest])} />
        </Card>
      );
    }
    return <UpToDate u={u} onRead={onRead} />;
  };

  return (
    <>
      {card()}
      {latest && (
        <OnAsk open={asking} onFail={() => setAsking(false)}>
          <UpdateDialog version={latest.version} open={asking} onOpenChange={setAsking} onStarted={follow} />
        </OnAsk>
      )}
    </>
  );
}

function updaterText(u: UpdatesView, app: DesktopInstall | undefined): string | null {
  if (u.installed_with === "helm" || manual(u) || onOwnComputer(u, app)) return null;
  if (u.updater.state === "not_installed") return t("instance.updates.noUpdater", "The updater is off; run the installer with --updater to turn it on.");
  if (u.updater.state === "unreachable") return t("instance.updates.updaterDown", "The updater doesn't answer; check that its container runs.");
  return null;
}

function UpToDate({ u, onRead }: { u: UpdatesView; onRead: Read }) {
  const news = useQuery(whatsNewQuery);
  const running = news.data?.running;
  const updater = updaterText(u, useDesktopInstall());
  const { error, last_success_at: last } = u.check;
  return (
    <PageHead>
      <section aria-label={t("instance.version", "Version")} className="flex flex-col gap-8">
        <Head
          place="page"
          version={u.current}
          action={news.isPending ? <Skeleton shape="field" className="w-120" /> : running?.version === u.current && <Notes onClick={() => onRead([running])} />}
        >
          {error ? (
            <>
              <Status tone="warning" icon={icons.warning}>
                {t("instance.updates.lastCheckFailed", "The last check failed")}
              </Status>
              <Dot />
              <span>{checkErrorText(error)}</span>
            </>
          ) : (
            <>
              {u.state === "up_to_date" && (
                <>
                  <Status tone="success" icon={icons.success}>
                    {t("instance.updates.upToDate", "Up to date")}
                  </Status>
                  <Dot />
                </>
              )}
              <CheckLine u={u} />
            </>
          )}
        </Head>
        {error && (
          <Text variant="small" tone="secondary" className="flex flex-wrap items-center gap-x-8">
            <span>
              {last && u.state === "up_to_date"
                ? t("instance.updates.upToDateWhen", "Up to date when last checked, {when}. Kaeso tries again by itself.", { when: whenChecked(last) })
                : t("instance.updates.triesAgain", "Kaeso tries again by itself.")}
            </span>
            <Dot />
            <CheckNow />
          </Text>
        )}
        {updater && <Status tone="warning">{updater}</Status>}
      </section>
    </PageHead>
  );
}
