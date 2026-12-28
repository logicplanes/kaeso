import { useId, useState, type ReactNode } from "react";
import { useQuery, type UseQueryResult } from "@tanstack/react-query";
import {
  AboutHeader,
  AppFrame,
  Badge,
  Button,
  Empty,
  KeyValue,
  Link,
  PageHeader,
  SettingsPanel,
  Skeleton,
  Status,
  Text,
  TextAction,
  VisuallyHidden,
  icons,
  useCopy,
} from "@logicplanes/kaeso-ui";
import { formatDate } from "@logicplanes/kaeso-ui/format";
import license from "../../../../../LICENSE?raw";
import { version as consoleVersion } from "../../../package.json";
import { isApiError } from "~/api/errors";
import type { UpdatesView, WhatsNewView } from "~/api/generated/types";
import { updatesQuery } from "~/api/queries/instance";
import { whatsNewQuery } from "~/api/queries/whats-new";
import { useSession } from "~/auth/session";
import { checkErrorText, starsText } from "~/features/instance/update-words";
import { browserInfo } from "~/format/browser";
import { locale, t } from "~/i18n";
import { OnAsk } from "~/kaeso/on-ask";
import { CheckLine, CheckNow, Dot } from "~/kaeso/release/check-line";
import { ReleaseBrief } from "~/kaeso/release/release-brief";
import { lazyReady } from "~/shell/lazy-ready";
import { usePageTitle } from "~/shell/title";
import { useBar } from "~/shell/use-phone";

const ReleaseNotes = lazyReady(() => import("~/kaeso/release/release-notes").then((m) => m.ReleaseNotes));

const REPOSITORY = "https://github.com/logicplanes/kaeso";
// The copyright line is the license's own, so the two never disagree.
const COPYRIGHT = license.replace(/^[\s\S]*?Copyright \(c\) ([^\n]+)[\s\S]*$/, "© $1");

// kaeso.app and docs.kaeso.app in the console's language. Not ~/format/docs or LoadFailed: modules the overviews share
// split into files of their own once this lazy page imports them too, which every page's first load then names.
function site(host: string, path: string): string {
  const current = locale();
  return `https://${host}${current === "en" ? "" : `/${current}`}${path}`;
}

function Failed({ title, query, size }: { title: string; query: UseQueryResult<unknown>; size?: "compact" }) {
  return (
    <Empty
      size={size ?? "lg"}
      tone="error"
      icon={icons.warning}
      title={title}
      description={isApiError(query.error) ? query.error.message : t("common.unreachable", "Can't reach the gateway; try again.")}
      actions={
        <Button size="sm" leadingIcon={icons.retry} loading={query.isFetching} onClick={() => void query.refetch()}>
          {t("common.tryAgain", "Try again")}
        </Button>
      }
    />
  );
}

// The console's license and notices as of the release it was built from.
const sourceFile = (file: string) => `${REPOSITORY}/blob/v${consoleVersion}/${file}`;

export function AboutPage() {
  const title = t("shell.settings.about", "About");
  const bar = useBar();
  usePageTitle(title);
  const session = useSession();
  // The shell keeps this answer for good; a bug report needs the version running now, after an update without a reload too.
  const news = useQuery({ ...whatsNewQuery, refetchOnMount: "always" });
  const admin = session.can_administer_instance;
  const updates = useQuery({ ...updatesQuery, enabled: admin });
  // The page waits here, not in a route loader, which every page's route tree would carry. Only the first answers
  // count: a refetch never takes the page back to its waiting frame.
  const [answered, setAnswered] = useState(false);
  if (!answered && !news.isPending && (!admin || !updates.isPending)) setAnswered(true);
  return (
    // AppFrame.Settings' header would stand above the wordmark; beside the sidebar the page keeps its h1 for assistive technology only.
    <>
      {bar && <PageHeader start={<AppFrame.MenuButton />} title={title} />}
      <AppFrame.Body>
        {!bar && <AppFrame.MenuButton floating />}
        {!bar && <h1 className="sr-only">{title}</h1>}
        <div className="mx-auto w-full max-w-settings">
          <div className="mx-gutter mt-24 mb-40 sm:mt-64 lg:mt-48">
            <AboutHeader
              tagline={t("account.about.tagline", "The open-source AI gateway you run yourself")}
              {...(!answered ? IDENTITY_LOADING : news.data ? identity(news.data, admin ? updates : undefined) : {})}
            />
            {!answered ? (
              <div className="mt-40 flex flex-col gap-10">
                <Skeleton shape="line" announce className="mb-10 w-96" />
                <Skeleton shape="line" className="w-full" />
                <Skeleton shape="line" className="w-full" />
                <Skeleton shape="line" className="w-240" />
              </div>
            ) : (
              <>
                {news.data ? (
                  <>
                    <OldPage running={news.data.running.version} />
                    <News running={news.data.running} />
                  </>
                ) : (
                  <Failed query={news} title={t("account.about.failed", "The running version couldn't load")} />
                )}
                <Problem news={news.data} installedWith={admin ? (updates.data?.installed_with ?? null) : undefined} />
                <Colophon stars={updates.data?.github_stars} />
              </>
            )}
          </div>
        </div>
      </AppFrame.Body>
    </>
  );
}

const IDENTITY_LOADING = {
  version: <Skeleton shape="word" className="w-80" />,
  meta: (
    <span>
      <Skeleton shape="word" className="w-240" />
    </span>
  ),
};

function identity({ running }: WhatsNewView, updates: UseQueryResult<UpdatesView> | undefined) {
  return {
    versionLabel: t("account.about.kaesoVersion", "Version"),
    version: running.version,
    badge: running.prerelease && <Badge>{t("instance.updates.prerelease", "Pre-release")}</Badge>,
    meta: updates ? (
      <UpdateLine query={updates} />
    ) : (
      running.published_at && <span>{t("shell.whatsNew.published", "Published {date}", { date: formatDate(running.published_at) })}</span>
    ),
  };
}

const ToUpdates = ({ children }: { children: ReactNode }) => (
  <Link href="/settings/instance/updates" variant="standalone">
    {children}
  </Link>
);

// The same words, in the same place, as the head of Settings › Instance › Updates.
function UpdateLine({ query }: { query: UseQueryResult<UpdatesView> }) {
  const u = query.data;
  if (!u)
    return (
      <>
        <Status
          tone="warning"
          icon={icons.warning}
          hint={isApiError(query.error) ? query.error.message : t("common.unreachable", "Can't reach the gateway; try again.")}
        >
          {t("instance.updates.failed", "The update status couldn't load")}
        </Status>
        <Dot />
        <TextAction loading={query.isFetching} onClick={() => void query.refetch()}>
          {t("common.tryAgain", "Try again")}
        </TextAction>
      </>
    );
  if (u.job?.state === "running")
    return (
      <>
        <Status tone="info">{t("instance.updates.runningTitle", "Updating to Kaeso {version}", { version: u.job.to })}</Status>
        <Dot />
        <ToUpdates>{t("account.about.followUpdate", "See how far it is")}</ToUpdates>
      </>
    );
  if (u.latest)
    return (
      <>
        <Status tone="info">{t("account.about.isOut", "{version} is out", { version: u.latest.version })}</Status>
        <Dot />
        <ToUpdates>{t("account.about.seeUpdate", "See what it brings")}</ToUpdates>
      </>
    );
  return (
    <>
      {u.check.error ? (
        <>
          <Status tone="warning" icon={icons.warning}>
            {t("instance.updates.lastCheckFailed", "The last check failed")}
          </Status>
          <Dot />
          <span>{checkErrorText(u.check.error)}</span>
          <Dot />
          <CheckNow />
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
    </>
  );
}

// The gateway answers with its version, this page was built with its own. They part after an update, until the page is
// loaded again.
function OldPage({ running }: { running: string }) {
  if (running === consoleVersion) return null;
  return (
    <div className="mt-12">
      <Status tone="warning" icon={icons.warning} wrap>
        {t("account.about.differs", "This page is still {old}. Reload it to get the console of {version}.", { old: consoleVersion, version: running })}
      </Status>
    </div>
  );
}

function SectionHead({ id, title, action }: { id: string; title: string; action?: ReactNode }) {
  return (
    <div className="flex items-center justify-between gap-16">
      <Text as="h2" id={id} variant="body-lg" weight="semibold" className="my-5">
        {title}
      </Text>
      {action}
    </div>
  );
}

function News({ running }: { running: WhatsNewView["running"] }) {
  const heading = useId();
  const [reading, setReading] = useState(false);
  if (!running.notes.trim()) return null;
  return (
    <section aria-labelledby={heading} className="mt-32">
      <SectionHead
        id={heading}
        title={t("account.about.newIn", "New in {version}", { version: running.version })}
        action={
          <Button size="sm" onClick={() => setReading(true)}>
            {t("instance.updates.releaseNotes", "Release notes")}
          </Button>
        }
      />
      <div className="mt-8">
        <ReleaseBrief notes={running.notes} quiet />
      </div>
      <OnAsk open={reading} onFail={() => setReading(false)}>
        <ReleaseNotes releases={[running]} open={reading} onClose={() => setReading(false)} />
      </OnAsk>
    </section>
  );
}

interface Detail {
  label: string;
  value: string;
}

function installedWithText(how: UpdatesView["installed_with"]): string {
  return how === "helm" ? t("account.about.helm", "Helm on Kubernetes") : "Docker Compose";
}

function browserText(versioned: boolean): string | null {
  const { browser: full, system } = browserInfo(navigator.userAgent, navigator.maxTouchPoints);
  const browser = versioned ? full : (full?.replace(/ \d+$/, "") ?? null);
  if (browser && system) return t("account.about.browserOn", "{browser} on {system}", { browser, system });
  return browser ?? system;
}

function details(news: WhatsNewView | undefined, installedWith: UpdatesView["installed_with"] | null | undefined): Detail[] {
  const list: Detail[] = [];
  if (news) list.push({ label: t("account.about.kaesoVersion", "Version"), value: news.running.version });
  list.push({ label: t("account.about.console", "Console"), value: consoleVersion });
  if (installedWith) list.push({ label: t("account.about.installedWith", "Installed with"), value: installedWithText(installedWith) });
  const browser = browserText(true);
  if (browser) list.push({ label: t("account.about.browser", "Browser"), value: browser });
  return list;
}

// Which Kaeso, how it runs and what shows it, in one line; the browser's and the console's versions stand under it.
function summary(news: WhatsNewView | undefined, installedWith: UpdatesView["installed_with"] | null | undefined): string {
  const version = news?.running.version ?? consoleVersion;
  return [t("instance.updates.release", "Kaeso {version}", { version }), installedWith && installedWithText(installedWith), browserText(false)]
    .filter(Boolean)
    .join(", ");
}

function Problem({ news, installedWith }: { news: WhatsNewView | undefined; installedWith: UpdatesView["installed_with"] | null | undefined }) {
  const heading = useId();
  const shown = useId();
  const [open, setOpen] = useState(false);
  const { copied, copy } = useCopy(2000);
  const list = details(news, installedWith);
  const copyLabel = t("account.about.copy", "Copy details");
  const copiedLabel = t("account.about.copied", "Copied");
  return (
    <section aria-labelledby={heading} className="mt-32">
      <SectionHead id={heading} title={t("account.about.problem", "Something not right?")} />
      <SettingsPanel padding="compact" className="mt-8">
        <div className="flex flex-wrap items-center gap-x-16 gap-y-12">
          <div className="min-w-0 flex-1 basis-240">
            <TextAction
              className="text-start whitespace-normal"
              trailingIcon={open ? icons.chevronUp : icons.chevronDown}
              aria-expanded={open}
              aria-controls={shown}
              onClick={() => setOpen(!open)}
            >
              <Text variant="small" tone="secondary">
                {summary(news, installedWith)}
              </Text>
            </TextAction>
          </div>
          <div className="flex flex-wrap items-center gap-8">
            <Button
              size="sm"
              leadingIcon={copied ? icons.check : icons.copy}
              reserveLabels={[copyLabel, copiedLabel]}
              onClick={() => void copy(list.map((d) => t("account.about.detailLine", "{label}: {value}", { label: d.label, value: d.value })).join("\n"))}
            >
              {copied ? copiedLabel : copyLabel}
            </Button>
            <Button size="sm" href={`${REPOSITORY}/issues/new/choose`} target="_blank" rel="noopener noreferrer" trailingIcon={icons.externalLink}>
              {t("account.about.report", "Report a problem")}
            </Button>
          </div>
        </div>
        <div id={shown} hidden={!open} className="flex flex-col hairline-t">
          <KeyValue className="mt-14" items={list} />
        </div>
      </SettingsPanel>
      <VisuallyHidden role="status">{copied ? t("account.about.copiedAll", "Details copied") : ""}</VisuallyHidden>
    </section>
  );
}

function Links({ label, links, className = "" }: { label: string; className?: string; links: { href: string; title: string; count?: string | null }[] }) {
  return (
    <Text as="nav" variant="small" aria-label={label} className={`flex flex-wrap gap-x-20 gap-y-12 ${className}`}>
      {links.map((l) => (
        <Link key={l.title} href={l.href} variant="quiet" external={false} target="_blank" rel="noopener noreferrer">
          {l.title}
          {l.count && <span className="tabular"> {l.count}</span>}
          <VisuallyHidden> {t("common.newTab", "(opens in a new tab)")}</VisuallyHidden>
        </Link>
      ))}
    </Text>
  );
}

function Colophon({ stars }: { stars: number | null | undefined }) {
  return (
    <footer className="mt-32 flex flex-col gap-12 hairline-t">
      <Links
        className="mt-20"
        label={t("account.about.more", "More about Kaeso")}
        links={[
          { href: site("docs.kaeso.app", "/"), title: t("account.about.docs", "Documentation") },
          { href: site("kaeso.app", "/changelog"), title: t("account.about.changelog", "Changelog") },
          { href: site("kaeso.app", ""), title: t("account.about.website", "Website") },
          { href: REPOSITORY, title: t("account.about.source", "Source code") },
          { href: REPOSITORY, title: t("instance.updates.star", "Star on GitHub"), count: starsText(stars) },
        ]}
      />
      <div className="flex flex-wrap gap-x-20 gap-y-12">
        <Text variant="small" tone="secondary">
          {COPYRIGHT}
        </Text>
        <Links
          label={t("account.about.legal", "License and notices")}
          links={[
            { href: sourceFile("LICENSE"), title: t("account.about.license", "MIT License") },
            { href: sourceFile("NOTICE.md"), title: t("account.about.notices", "Notices") },
            { href: `${REPOSITORY}/security/policy`, title: t("account.about.security", "Security policy") },
          ]}
        />
      </div>
    </footer>
  );
}
